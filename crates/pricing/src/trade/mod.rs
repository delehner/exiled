//! PoE 2 trade API (`/api/trade2`), isolated behind [`crate::RarePriceSource`].
//!
//! Undocumented endpoint, so: optional (off by default in the app), one search plus one
//! fetch of the cheapest listings per key press or "Search again" click, no retries, a
//! client-side rate limiter fed by the `X-Rate-Limit-*` headers, results cached per
//! (league, query), an identifiable User-Agent, and no credentials or cookies at all
//! (reqwest is built without its cookie store, so the `POESESSID` the server hands out is
//! dropped). If the API starts asking for a login, we report it instead of working around
//! it. See `docs/adr/0002` and `0005`.

pub(crate) mod listings;
pub(crate) mod query;
mod rate_limit;

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex as StdMutex, PoisonError};
use std::time::{Duration, Instant};

use reqwest::StatusCode;
use serde::Deserialize;
use tokio::sync::Mutex;

use crate::{
    BoxFuture, Error, ItemSearch, ListingsPage, Quote, RareOptions, RarePriceSource, RareRequest,
    RareSearch, TradeFilters, encode, http_reason,
};
use item_parser::Item;
use listings::{FetchResponse, SearchResponse};
pub(crate) use query::CATEGORIES;
use query::{StatIndex, StatsResponse};
use rate_limit::{Policy, RateLimiter};

/// The stat list changes with patches; reload it once a day at most.
const STATS_REFRESH: Duration = Duration::from_secs(24 * 60 * 60);
/// Backoff after a 429 without a usable `Retry-After` header.
const DEFAULT_BACKOFF: Duration = Duration::from_secs(60);
/// After a failed stat list download, don't ask again on every key press.
const STATS_BACKOFF: Duration = Duration::from_secs(60);
const CACHE_CAP: usize = 256;
/// Listings per fetch: the trade fetch endpoint returns at most ten.
const PAGE_SIZE: usize = 10;

pub(crate) struct TradeSource {
    http: reqwest::Client,
    base_url: String,
    cache_ttl: Duration,
    stats: Mutex<Option<(Instant, Arc<StatIndex>)>>,
    /// Base type names of `/api/trade2/data/items`, to split a magic item's name line.
    /// Same refresh, rate-limit policy and backoff as the stat list; downloaded only by a
    /// trade search or "Filters" of a magic item that needs it.
    bases: Mutex<Option<(Instant, Arc<HashSet<String>>)>>,
    /// Item art of `/api/trade2/data/static`, kept for the session once downloaded.
    static_icons: Mutex<Option<Arc<HashMap<String, String>>>>,
    limiter: StdMutex<RateLimiter>,
    /// (league, listing count + search body) → quote without `skipped_mods` and `filters`
    /// (several filter sets give the same body, e.g. different disabled stats).
    cache: StdMutex<HashMap<(String, String), (Instant, Quote)>>,
    /// (league, search body) → the listings fetched so far, for "Listings" and "Load more".
    /// Same lifetime as `cache`; the ids of the whole search stay here, so "Load more" and
    /// "Copy whisper" never take ids from the webview.
    pages: StdMutex<HashMap<(String, String), (Instant, ListingsPage)>>,
}

#[derive(Debug, Deserialize)]
struct ApiError {
    error: ApiErrorBody,
}

#[derive(Debug, Deserialize)]
struct ApiErrorBody {
    message: String,
}

impl TradeSource {
    pub(crate) fn new(base_url: &str, user_agent: &str, cache_ttl: Duration) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(user_agent)
            .timeout(Duration::from_secs(15))
            .build()
            .expect("valid reqwest client");
        Self {
            http,
            base_url: base_url.trim_end_matches('/').to_string(),
            cache_ttl,
            stats: Mutex::new(None),
            bases: Mutex::new(None),
            static_icons: Mutex::new(None),
            limiter: StdMutex::new(RateLimiter::default()),
            cache: StdMutex::new(HashMap::new()),
            pages: StdMutex::new(HashMap::new()),
        }
    }

    async fn stat_index(&self) -> Result<Arc<StatIndex>, Error> {
        let mut stats = self.stats.lock().await;
        if let Some((at, index)) = stats.as_ref()
            && at.elapsed() < STATS_REFRESH
        {
            return Ok(index.clone());
        }
        self.lock_limiter()
            .acquire(&[Policy::Stats], Instant::now())
            .map_err(|wait| Error::Cooldown {
                wait_secs: round_up(wait),
            })?;
        match self.download_stats().await {
            Ok(index) => {
                *stats = Some((Instant::now(), index.clone()));
                Ok(index)
            }
            Err(e) => {
                // A 429 already blocked the policy for its Retry-After; anything else
                // gets a fixed backoff.
                if !matches!(e, Error::RateLimited { .. }) {
                    self.lock_limiter()
                        .block(Policy::Stats, Instant::now(), STATS_BACKOFF);
                }
                Err(e)
            }
        }
    }

    /// The trade site's base names, downloaded on first need and kept for a day like the
    /// stat list (same policy and backoff).
    async fn base_list(&self) -> Result<Arc<HashSet<String>>, Error> {
        let mut bases = self.bases.lock().await;
        if let Some((at, list)) = bases.as_ref()
            && at.elapsed() < STATS_REFRESH
        {
            return Ok(list.clone());
        }
        self.lock_limiter()
            .acquire(&[Policy::Stats], Instant::now())
            .map_err(|wait| Error::Cooldown {
                wait_secs: round_up(wait),
            })?;
        let url = format!("{}/api/trade2/data/items", self.base_url);
        let downloaded = async {
            let res = self.http.get(&url).send().await.map_err(unavailable)?;
            let res = check_status(res, Policy::Stats, &self.limiter).await?;
            let list = base_names(read_json::<ItemsResponse>(res).await?);
            if list.is_empty() {
                return Err(Error::Rejected("empty item list".into()));
            }
            Ok(Arc::new(list))
        }
        .await;
        match downloaded {
            Ok(list) => {
                *bases = Some((Instant::now(), list.clone()));
                Ok(list)
            }
            Err(e) => {
                if !matches!(e, Error::RateLimited { .. }) {
                    self.lock_limiter()
                        .block(Policy::Stats, Instant::now(), STATS_BACKOFF);
                }
                Err(e)
            }
        }
    }

    /// The base list already in memory, without waiting.
    fn cached_bases(&self) -> Option<Arc<HashSet<String>>> {
        let bases = self.bases.try_lock().ok()?;
        bases
            .as_ref()
            .filter(|(at, _)| at.elapsed() < STATS_REFRESH)
            .map(|(_, list)| list.clone())
    }

    /// The item with its magic base split, loading the base list only when the item needs
    /// it. Without the list (failed download, rate limit) the item is searched as it is.
    async fn with_base<'a>(&self, item: &'a Item) -> Cow<'a, Item> {
        if !needs_base(item) {
            return Cow::Borrowed(item);
        }
        match self.base_list().await {
            Ok(list) => resolved(item, &list),
            Err(e) => {
                log::debug!("trade base list unavailable: {e}");
                Cow::Borrowed(item)
            }
        }
    }

    /// The item art of the static data, downloaded on first use and then kept for the
    /// session. Shares the stat list's rate-limit policy (data, not searches) and backoff.
    async fn static_icon_map(&self) -> Result<Arc<HashMap<String, String>>, Error> {
        let mut known = self.static_icons.lock().await;
        if let Some(icons) = known.as_ref() {
            return Ok(icons.clone());
        }
        self.lock_limiter()
            .acquire(&[Policy::Stats], Instant::now())
            .map_err(|wait| Error::Cooldown {
                wait_secs: round_up(wait),
            })?;
        let url = format!("{}/api/trade2/data/static", self.base_url);
        let downloaded = async {
            let res = self.http.get(&url).send().await.map_err(unavailable)?;
            let res = check_status(res, Policy::Stats, &self.limiter).await?;
            let body: StaticResponse = read_json(res).await?;
            Ok::<_, Error>(Arc::new(icons_of_static(&body)))
        }
        .await;
        match downloaded {
            Ok(icons) => {
                *known = Some(icons.clone());
                Ok(icons)
            }
            Err(e) => {
                if !matches!(e, Error::RateLimited { .. }) {
                    self.lock_limiter()
                        .block(Policy::Stats, Instant::now(), STATS_BACKOFF);
                }
                Err(e)
            }
        }
    }

    async fn download_stats(&self) -> Result<Arc<StatIndex>, Error> {
        let url = format!("{}/api/trade2/data/stats", self.base_url);
        let res = self.http.get(&url).send().await.map_err(unavailable)?;
        let res = check_status(res, Policy::Stats, &self.limiter).await?;
        let index = StatIndex::from_response(read_json::<StatsResponse>(res).await?);
        if index.len() == 0 {
            return Err(Error::Rejected("empty stat list".into()));
        }
        Ok(Arc::new(index))
    }

    /// The trade site's league ids (`/api/trade2/data/leagues`, PoE 2 realm only, no SSF or
    /// private league): exactly what a search takes. One request, under a policy of its own
    /// (its backoff after a failure, and any `Retry-After`), so a failed league list never
    /// holds back the stat list the next rare's price check needs.
    async fn download_leagues(&self) -> Result<Vec<String>, Error> {
        self.lock_limiter()
            .acquire(&[Policy::Leagues], Instant::now())
            .map_err(|wait| Error::Cooldown {
                wait_secs: round_up(wait),
            })?;
        let url = format!("{}/api/trade2/data/leagues", self.base_url);
        let downloaded = async {
            let res = self.http.get(&url).send().await.map_err(unavailable)?;
            let res = check_status(res, Policy::Leagues, &self.limiter).await?;
            let body: LeaguesResponse = read_json(res).await?;
            let list = leagues_of(body);
            if list.is_empty() {
                return Err(Error::TradeUnavailable("unexpected answer".into()));
            }
            Ok(list)
        }
        .await;
        if let Err(e) = &downloaded
            && !matches!(e, Error::RateLimited { .. })
        {
            self.lock_limiter()
                .block(Policy::Leagues, Instant::now(), STATS_BACKOFF);
        }
        downloaded
    }

    fn lock_limiter(&self) -> std::sync::MutexGuard<'_, RateLimiter> {
        self.limiter.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn cached(&self, key: &(String, String)) -> Option<Quote> {
        let cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        cache
            .get(key)
            .filter(|(at, _)| at.elapsed() < self.cache_ttl)
            .map(|(_, q)| q.clone())
    }

    fn remember(&self, key: (String, String), quote: Quote) {
        let mut cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        let ttl = self.cache_ttl;
        cache.retain(|_, (at, _)| at.elapsed() < ttl);
        if cache.len() >= CACHE_CAP {
            cache.clear();
        }
        cache.insert(key, (Instant::now(), quote));
    }

    /// The filters, the lines left out and the search body of a request.
    async fn prepare(
        &self,
        req: &RareRequest<'_>,
    ) -> Result<(TradeFilters, Vec<String>, String), Error> {
        let (filters, skipped, body) = match req.search {
            RareSearch::Item(item) => {
                let index = self.stat_index().await?;
                let item = self.with_base(item).await;
                let search = index.filters(&item, req.options)?;
                // Built from the stat list: not held to the edit rules, never fails.
                let body = query::default_body(&search.filters);
                (search.filters, search.skipped, body)
            }
            RareSearch::FracturedBase(item) => {
                let search = self.stat_index().await?.fractured_base(item, req.options)?;
                let body = query::default_body(&search.filters);
                (search.filters, search.skipped, body)
            }
            RareSearch::Craft(target) => {
                let search = self.stat_index().await?.craft_target(target, req.options)?;
                let body = query::default_body(&search.filters);
                (search.filters, search.skipped, body)
            }
            // Edited filters already carry stat ids: no stat list needed, but they come
            // from the webview, so they are validated.
            RareSearch::Filters(filters) => {
                let body = query::body(filters)?;
                (filters.clone(), Vec::new(), body)
            }
        };
        Ok((filters, skipped, body.to_string()))
    }

    /// One search and one fetch of the first ten results (a whole listings page, whatever
    /// the quote needs), the pair reserved together in the rate limiter: either both fit
    /// in the limits, or nothing is sent.
    async fn search_and_fetch(
        &self,
        league: &str,
        body: String,
    ) -> Result<(SearchResponse, FetchResponse), Error> {
        self.lock_limiter()
            .acquire(&[Policy::Search, Policy::Fetch], Instant::now())
            .map_err(rate_limited)?;

        let url = format!(
            "{}/api/trade2/search/poe2/{}",
            self.base_url,
            encode(league)
        );
        let res = self
            .http
            .post(&url)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body)
            .send()
            .await
            .map_err(unavailable)?;
        let res = check_status(res, Policy::Search, &self.limiter)
            .await
            .map_err(|e| unknown_league(e, league))?;
        let search: SearchResponse = read_json(res).await?;
        if search.result.is_empty() || search.total == Some(0) {
            return Err(Error::NoListings);
        }
        let fetch = self
            .fetch(
                &search.id,
                &search.result[..search.result.len().min(PAGE_SIZE)],
            )
            .await?;
        Ok((search, fetch))
    }

    /// One fetch of up to ten listings of a search. The caller reserved the rate limit.
    async fn fetch(&self, search_id: &str, ids: &[String]) -> Result<FetchResponse, Error> {
        let ids = ids
            .iter()
            .map(|id| encode(id))
            .collect::<Vec<_>>()
            .join(",");
        let url = format!(
            "{}/api/trade2/fetch/{ids}?query={}&realm=poe2",
            self.base_url,
            encode(search_id)
        );
        let res = self.http.get(&url).send().await.map_err(unavailable)?;
        let res = check_status(res, Policy::Fetch, &self.limiter).await?;
        read_json(res).await
    }

    fn page_url(&self, league: &str, search_id: &str) -> String {
        format!(
            "{}/trade2/search/poe2/{}/{}",
            self.base_url,
            encode(league),
            encode(search_id)
        )
    }

    fn remember_page(&self, key: (String, String), page: ListingsPage) {
        let mut pages = self.pages.lock().unwrap_or_else(PoisonError::into_inner);
        let ttl = self.cache_ttl;
        pages.retain(|_, (at, _)| at.elapsed() < ttl);
        if pages.len() >= CACHE_CAP {
            pages.clear();
        }
        pages.insert(key, (Instant::now(), page));
    }

    fn page(&self, key: &(String, String)) -> Option<ListingsPage> {
        let pages = self.pages.lock().unwrap_or_else(PoisonError::into_inner);
        pages
            .get(key)
            .filter(|(at, _)| at.elapsed() < self.cache_ttl)
            .map(|(_, p)| p.clone())
    }

    fn page_by_search_id(&self, search_id: &str) -> Option<((String, String), ListingsPage)> {
        let pages = self.pages.lock().unwrap_or_else(PoisonError::into_inner);
        pages
            .iter()
            .find(|(_, (at, p))| p.search_id == search_id && at.elapsed() < self.cache_ttl)
            .map(|(k, (_, p))| (k.clone(), p.clone()))
    }

    fn new_page(
        &self,
        league: &str,
        search: &SearchResponse,
        fetch: &FetchResponse,
    ) -> ListingsPage {
        let listings = listings::to_listings(fetch);
        ListingsPage {
            league: league.to_string(),
            search_id: search.id.clone(),
            total: search.total.unwrap_or(search.result.len() as u32),
            has_more: search.result.len() > fetch.result.len(),
            listings,
            url: self.page_url(league, &search.id),
            filters: None,
            skipped_mods: Vec::new(),
            ids: search.result.clone(),
            fetched: fetch.result.len(),
        }
    }

    async fn quote_inner(&self, req: RareRequest<'_>) -> Result<Quote, Error> {
        let (filters, skipped, body) = self.prepare(&req).await?;
        let n = usize::from(req.options.listings);
        let key = (req.league.to_string(), format!("{n}:{body}"));
        if let Some(quote) = self.cached(&key) {
            return Ok(Quote {
                skipped_mods: skipped,
                filters: Some(filters),
                ..quote
            });
        }

        let (search, fetch) = self.search_and_fetch(req.league, body.clone()).await?;
        // Every listing of the page is fetched, so the page cached below is whole whatever
        // `n` is; the quote still uses the cheapest `n`.
        let summary = listings::summarize(&fetch, req.rates, n)?;
        let page = self.new_page(req.league, &search, &fetch);
        let quote = trade_quote(req.league, &page.url, summary, listings::first_icon(&fetch));
        // The same fetch also answers "Listings" for this search, without another request.
        self.remember_page((req.league.to_string(), body), page);
        self.remember(key, quote.clone());
        Ok(Quote {
            skipped_mods: skipped,
            filters: Some(filters),
            ..quote
        })
    }

    /// The first page of listings of a search (ten at most), from the page the last quote
    /// of the same search fetched when there is one, else one search and one fetch.
    async fn listings_inner(&self, req: RareRequest<'_>) -> Result<ListingsPage, Error> {
        let (filters, skipped, body) = self.prepare(&req).await?;
        let key = (req.league.to_string(), body.clone());
        let page = match self.page(&key) {
            Some(page) => page,
            None => {
                let (search, fetch) = self.search_and_fetch(req.league, body.clone()).await?;
                let page = self.new_page(req.league, &search, &fetch);
                // Nothing on the page has a price, but the search has more: the empty page
                // is returned (the view says so) and "Load more" stays the player's click,
                // one search and one fetch per click.
                if page.listings.is_empty() && !page.has_more {
                    return Err(Error::NoConvertibleListings);
                }
                // A quote of the same search needs no request of its own.
                if usize::from(req.options.listings) == PAGE_SIZE
                    && let Ok(summary) = listings::summarize(&fetch, req.rates, PAGE_SIZE)
                {
                    let quote =
                        trade_quote(req.league, &page.url, summary, listings::first_icon(&fetch));
                    self.remember(
                        (req.league.to_string(), format!("{PAGE_SIZE}:{body}")),
                        quote,
                    );
                }
                self.remember_page(key, page.clone());
                page
            }
        };
        Ok(ListingsPage {
            filters: Some(filters),
            skipped_mods: skipped,
            ..page
        })
    }

    /// The next ten listings of a search the cache still holds: one fetch, no search.
    /// `Ok(None)` when the search is no longer cached (the player searches again).
    async fn more_inner(&self, search_id: &str) -> Result<Option<ListingsPage>, Error> {
        let Some((key, mut page)) = self.page_by_search_id(search_id) else {
            return Ok(None);
        };
        let from = page.fetched;
        if from >= page.ids.len() {
            return Ok(Some(page));
        }
        let to = page.ids.len().min(from + PAGE_SIZE);
        self.lock_limiter()
            .acquire(&[Policy::Fetch], Instant::now())
            .map_err(rate_limited)?;
        let fetch = self.fetch(&page.search_id, &page.ids[from..to]).await?;
        page.fetched = to;
        page.has_more = to < page.ids.len();
        page.listings.extend(listings::to_listings(&fetch));
        self.remember_page(key, page.clone());
        Ok(Some(page))
    }

    /// The listing's whisper text, from the cached search; `None` when the search expired
    /// or the listing has none.
    fn whisper_inner(&self, search_id: &str, listing_id: &str) -> Option<String> {
        let (_, page) = self.page_by_search_id(search_id)?;
        page.listings
            .into_iter()
            .find(|l| l.id == listing_id)?
            .whisper
    }

    fn page_url_inner(&self, search_id: &str) -> Option<String> {
        self.page_by_search_id(search_id).map(|(_, p)| p.url)
    }
}

/// `GET /api/trade2/data/static`: the trade site's static categories. Each entry names an
/// item (`text`) and its art (`image`, a path on the CDN).
#[derive(Debug, Deserialize)]
struct StaticResponse {
    #[serde(default)]
    result: Vec<StaticCategory>,
}

#[derive(Debug, Deserialize)]
struct StaticCategory {
    #[serde(default)]
    entries: Vec<StaticEntry>,
}

#[derive(Debug, Deserialize)]
struct StaticEntry {
    #[serde(default)]
    text: String,
    #[serde(default)]
    image: Option<String>,
}

/// The CDN the static `image` paths are relative to.
const CDN: &str = "https://web.poecdn.com";

/// Icon URL by name for the entries with a relative `image` path (put on the CDN). Absolute
/// or empty values are left out; the icon cache checks the host again before any download.
fn icons_of_static(response: &StaticResponse) -> HashMap<String, String> {
    response
        .result
        .iter()
        .flat_map(|category| category.entries.iter())
        .filter_map(|entry| {
            let path = entry.image.as_deref()?;
            if entry.text.is_empty() || !path.starts_with('/') {
                return None;
            }
            Some((entry.text.clone(), format!("{CDN}{path}")))
        })
        .collect()
}

/// `/api/trade2/data/leagues`.
#[derive(Deserialize)]
struct LeaguesResponse {
    result: Vec<TradeLeague>,
}

#[derive(Deserialize)]
struct TradeLeague {
    id: String,
    #[serde(default)]
    realm: Option<String>,
}

/// The league ids of a `data/leagues` answer, in the site's order: PoE 2 realm only (an
/// entry without a realm is kept), no SSF or private league, no blank or repeated id.
fn leagues_of(body: LeaguesResponse) -> Vec<String> {
    let mut list: Vec<String> = Vec::new();
    for league in body.result {
        let id = league.id.trim();
        let poe2 = league
            .realm
            .as_deref()
            .is_none_or(|r| r.eq_ignore_ascii_case("poe2"));
        if poe2
            && !id.is_empty()
            && !crate::leagues::is_excluded(id)
            && !list.iter().any(|l| l.eq_ignore_ascii_case(id))
        {
            list.push(id.to_owned());
        }
    }
    list
}

impl RarePriceSource for TradeSource {
    fn leagues(&self) -> BoxFuture<'_, Result<Vec<String>, Error>> {
        Box::pin(self.download_leagues())
    }

    fn static_icons(&self) -> BoxFuture<'_, Result<Arc<HashMap<String, String>>, Error>> {
        Box::pin(self.static_icon_map())
    }

    fn quote<'a>(&'a self, req: RareRequest<'a>) -> BoxFuture<'a, Result<Quote, Error>> {
        Box::pin(self.quote_inner(req))
    }

    fn warm_up(&self) -> BoxFuture<'_, Result<(), Error>> {
        Box::pin(async move { self.stat_index().await.map(|_| ()) })
    }

    fn filters<'a>(
        &'a self,
        item: &'a Item,
        options: RareOptions,
    ) -> BoxFuture<'a, Result<ItemSearch, Error>> {
        Box::pin(async move {
            let index = self.stat_index().await?;
            let item = self.with_base(item).await;
            item_search(&index, &item, options)
        })
    }

    fn editable_filters<'a>(
        &'a self,
        item: &'a Item,
        options: RareOptions,
    ) -> BoxFuture<'a, Result<ItemSearch, Error>> {
        Box::pin(async move {
            let index = self.stat_index().await?;
            let item = self.with_base(item).await;
            editable_item_search(&index, &item, options)
        })
    }

    fn editable_search(&self, item: &Item, options: RareOptions) -> Option<ItemSearch> {
        // Only a stat list already in memory: no download, no wait on one in progress.
        let index = self.stats.try_lock().ok()?.as_ref()?.1.clone();
        let item = match self.cached_bases() {
            Some(list) => resolved(item, &list),
            None => Cow::Borrowed(item),
        };
        editable_item_search(&index, &item, options).ok()
    }

    fn resolve_base(&self, item: &mut Item) -> bool {
        if !needs_base(item) {
            return false;
        }
        self.cached_bases()
            .is_some_and(|list| item_parser::resolve_magic_base(item, |b| list.contains(b)))
    }

    fn listings<'a>(&'a self, req: RareRequest<'a>) -> BoxFuture<'a, Result<ListingsPage, Error>> {
        Box::pin(self.listings_inner(req))
    }

    fn more_listings<'a>(
        &'a self,
        search_id: &'a str,
    ) -> BoxFuture<'a, Result<Option<ListingsPage>, Error>> {
        Box::pin(self.more_inner(search_id))
    }

    fn whisper(&self, search_id: &str, listing_id: &str) -> Option<String> {
        self.whisper_inner(search_id, listing_id)
    }

    fn trade_page_url(&self, search_id: &str) -> Option<String> {
        self.page_url_inner(search_id)
    }

    fn ready_in(&self) -> Duration {
        self.lock_limiter()
            .wait_for(&[Policy::Search, Policy::Fetch], Instant::now())
    }
}

pub(crate) fn trade_quote(
    league: &str,
    url: &str,
    summary: listings::Summary,
    icon: Option<String>,
) -> Quote {
    Quote {
        source: "trade".into(),
        source_url: Some(url.to_string()),
        league: league.to_string(),
        value: summary.value,
        unit: summary.unit,
        low: Some(summary.low),
        high: Some(summary.high),
        volume: Some(summary.count),
        skipped_mods: Vec::new(),
        filters: None,
        icon,
        fetched_at: None,
        ninja_unreachable: false,
        ninja_pair: None,
        samples: summary.samples,
    }
}

/// `/api/trade2/data/items`: item categories, each with its entries (base types; uniques
/// add a `name`).
#[derive(Debug, Deserialize)]
struct ItemsResponse {
    result: Vec<ItemGroup>,
}

#[derive(Debug, Deserialize)]
struct ItemGroup {
    id: String,
    entries: Vec<ItemEntry>,
}

#[derive(Debug, Deserialize)]
struct ItemEntry {
    #[serde(rename = "type")]
    kind: String,
}

/// The base type names a magic item can have: every category but currency and gems.
fn base_names(res: ItemsResponse) -> HashSet<String> {
    res.result
        .into_iter()
        .filter(|g| g.id != "currency" && g.id != "gem")
        .flat_map(|g| g.entries)
        .map(|e| e.kind)
        .filter(|k| !k.is_empty())
        .collect()
}

/// A magic item whose name line was not split (simple text, or affix names that did not
/// match).
fn needs_base(item: &Item) -> bool {
    item.rarity == item_parser::Rarity::Magic && item.name.is_none()
}

fn resolved<'a>(item: &'a Item, list: &HashSet<String>) -> Cow<'a, Item> {
    let mut owned = item.clone();
    if item_parser::resolve_magic_base(&mut owned, |b| list.contains(b)) {
        Cow::Owned(owned)
    } else {
        Cow::Borrowed(item)
    }
}

/// The default search of an item from a stat list, for `filters` (build cost): an item
/// with mods none of which match is an error.
fn item_search(index: &StatIndex, item: &Item, options: RareOptions) -> Result<ItemSearch, Error> {
    let search = index.filters(item, options)?;
    Ok(ItemSearch {
        filters: search.filters,
        skipped: search.skipped,
    })
}

/// The search the player edits (`editable_filters`, `editable_search`): always one, even
/// when no mod matched (R-F2-005, [`StatIndex::editable`]).
fn editable_item_search(
    index: &StatIndex,
    item: &Item,
    options: RareOptions,
) -> Result<ItemSearch, Error> {
    let search = index.editable(item, options)?;
    Ok(ItemSearch {
        filters: search.filters,
        skipped: search.skipped,
    })
}

fn rate_limited(wait: Duration) -> Error {
    Error::RateLimited {
        wait_secs: round_up(wait),
    }
}

/// No connection, timeout, error status or a body in another format: a short reason,
/// never the URL.
/// The body as `T`. An answer that is not what we read is told apart: a web page (a
/// Cloudflare challenge or a maintenance page) or JSON of another shape (the trade site
/// changed its format), never a bare decode error.
async fn read_json<T: serde::de::DeserializeOwned>(res: reqwest::Response) -> Result<T, Error> {
    let html = res
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.contains("html"));
    let bytes = res.bytes().await.map_err(unavailable)?;
    serde_json::from_slice(&bytes).map_err(|_| {
        Error::TradeUnavailable(
            if html || bytes.trim_ascii_start().starts_with(b"<") {
                "a web page instead of data"
            } else {
                "unexpected answer"
            }
            .into(),
        )
    })
}

fn unavailable(e: reqwest::Error) -> Error {
    Error::TradeUnavailable(http_reason(&e))
}

/// A search refused because of its league (e.g. a new league the trade site does not
/// list yet: a 400 that names the league, or a 404 for the league's search path) gets a
/// message that points at the league setting.
fn unknown_league(e: Error, league: &str) -> Error {
    match e {
        Error::Rejected(message) if message.to_ascii_lowercase().contains("league") => {
            Error::TradeUnknownLeague(league.to_owned())
        }
        Error::Refused(404) => Error::TradeUnknownLeague(league.to_owned()),
        e => e,
    }
}

fn round_up(wait: Duration) -> u64 {
    wait.as_secs() + u64::from(wait.subsec_nanos() > 0)
}

/// Feeds the limiter and turns error statuses into [`Error`]s. Never retries.
async fn check_status(
    res: reqwest::Response,
    policy: Policy,
    limiter: &StdMutex<RateLimiter>,
) -> Result<reqwest::Response, Error> {
    let now = Instant::now();
    let status = res.status();
    // `update` applies `Retry-After` and active penalties from `X-Rate-Limit-*-State`.
    let blocked_for = {
        let mut limiter = limiter.lock().unwrap_or_else(PoisonError::into_inner);
        limiter.update(policy, res.headers(), now);
        if status == StatusCode::TOO_MANY_REQUESTS && limiter.blocked_for(policy, now).is_none() {
            // 429 without a usable Retry-After or penalty: back off on our own.
            limiter.block(policy, now, DEFAULT_BACKOFF);
        }
        limiter.blocked_for(policy, now)
    };
    match status {
        s if s.is_success() => Ok(res),
        StatusCode::TOO_MANY_REQUESTS => Err(rate_limited(blocked_for.unwrap_or(DEFAULT_BACKOFF))),
        StatusCode::UNAUTHORIZED => Err(Error::LoginRequired),
        StatusCode::FORBIDDEN | StatusCode::NOT_FOUND => Err(Error::Refused(status.as_u16())),
        StatusCode::BAD_REQUEST => {
            let message = res
                .json::<ApiError>()
                .await
                .map(|e| e.error.message)
                .unwrap_or_else(|_| "bad request".into());
            Err(Error::Rejected(message.chars().take(200).collect()))
        }
        _ => match res.error_for_status() {
            Err(e) => Err(unavailable(e)),
            // Informational/redirect statuses that reqwest did not follow.
            Ok(_) => Err(Error::Refused(status.as_u16())),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Config, Pricer, RareOptions};

    const RING: &str = "Item Class: Rings\nRarity: Rare\nGrim Coil\nSapphire Ring\n--------\nItem Level: 81\n--------\n+24% to Cold Resistance (implicit)\n--------\n+68 to maximum Life\n+31% to Fire Resistance";

    /// A local HTTP server that answers one connection per canned (status, body) in
    /// order and records each request line. Offline stand-in for the trade API.
    fn serve(responses: Vec<(&'static str, String)>) -> (String, Arc<StdMutex<Vec<String>>>) {
        use std::io::{BufRead, BufReader, Read, Write};

        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(StdMutex::new(Vec::new()));
        let log = seen.clone();
        std::thread::spawn(move || {
            for (status, body) in responses {
                let Ok((stream, _)) = listener.accept() else {
                    return;
                };
                let mut reader = BufReader::new(stream);
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                log.lock().unwrap().push(line.trim().to_string());
                let mut len = 0;
                loop {
                    let mut header = String::new();
                    reader.read_line(&mut header).unwrap();
                    if header.trim().is_empty() {
                        break;
                    }
                    if let Some((k, v)) = header.split_once(':')
                        && k.eq_ignore_ascii_case("content-length")
                    {
                        len = v.trim().parse().unwrap();
                    }
                }
                let mut buf = vec![0; len];
                reader.read_exact(&mut buf).unwrap();
                let reply = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                reader.get_mut().write_all(reply.as_bytes()).unwrap();
            }
        });
        (url, seen)
    }

    fn offline_pricer(trade_url: &str) -> Pricer {
        let config = Config {
            league: Some("Standard".into()),
            // Nothing listens there: poe2scout is unavailable, trade still works.
            scout_url: "http://127.0.0.1:9".into(),
            trade_url: trade_url.into(),
            ..Config::default()
        };
        let rare = TradeSource::new(
            &config.trade_url,
            &config.user_agent,
            config.trade_cache_ttl,
        );
        let pricer = Pricer::with_rare_source(config, Box::new(rare));
        // The league list is known: no request for it before the canned answers.
        pricer.seed_trade_leagues(&["Standard", "Hardcore"]);
        pricer
    }

    #[tokio::test]
    async fn a_smaller_quote_still_caches_a_whole_page() {
        let stats = include_str!("../../tests/fixtures/trade_stats.json").to_string();
        let search = include_str!("../../tests/fixtures/trade_search.json").to_string();
        let fetch = include_str!("../../tests/fixtures/trade_fetch.json").to_string();
        let (url, seen) = serve(vec![
            ("200 OK", stats),
            ("200 OK", search),
            ("200 OK", fetch),
        ]);
        let pricer = offline_pricer(&url);
        let item = item_parser::parse(RING).unwrap();
        let few = RareOptions {
            listings: 3,
            ..RareOptions::default()
        };

        let quote = pricer.price_rare(&item, few).await.unwrap();
        assert_eq!(quote.volume, Some(3));
        let requests = seen.lock().unwrap().len();
        // "Listings" reuses that fetch: ten listings, no new request.
        let page = pricer
            .listings(RareSearch::Item(&item), RareOptions::default())
            .await
            .unwrap();
        assert_eq!(page.listings.len(), 10);
        assert!(page.has_more);
        assert_eq!(seen.lock().unwrap().len(), requests);
    }

    #[tokio::test]
    async fn a_page_without_prices_is_returned_and_more_waits_for_the_click() {
        let stats = include_str!("../../tests/fixtures/trade_stats.json").to_string();
        let search = include_str!("../../tests/fixtures/trade_search.json").to_string();
        let gone = format!(r#"{{"result":[{}]}}"#, ["null"; 10].join(","));
        let more = r#"{"result":[{"id":"x1","listing":{"price":{"amount":3,"currency":"divine"}},"item":{}},null]}"#.to_string();
        let (url, seen) = serve(vec![
            ("200 OK", stats),
            ("200 OK", search),
            ("200 OK", gone),
            ("200 OK", more),
        ]);
        let pricer = offline_pricer(&url);
        let item = item_parser::parse(RING).unwrap();

        let page = pricer
            .listings(RareSearch::Item(&item), RareOptions::default())
            .await
            .unwrap();
        assert!(page.listings.is_empty());
        assert!(page.has_more);
        // Stats, search and one fetch: nothing more was requested by itself.
        assert_eq!(seen.lock().unwrap().len(), 3);

        let page = pricer
            .more_listings(&page.search_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(page.listings.len(), 1);
        assert_eq!(seen.lock().unwrap().len(), 4);
    }

    #[tokio::test]
    async fn no_listings_still_gives_the_editable_search() {
        let stats = include_str!("../../tests/fixtures/trade_stats.json").to_string();
        let empty = r#"{"id":"q1","result":[],"total":0}"#.to_string();
        let (url, seen) = serve(vec![
            ("200 OK", stats),
            ("200 OK", empty.clone()),
            ("200 OK", empty),
        ]);
        let pricer = offline_pricer(&url);
        let item = item_parser::parse(RING).unwrap();

        // Before the stat list is loaded there is nothing to edit, and asking sends nothing.
        assert!(
            pricer
                .editable_search(&item, RareOptions::default())
                .is_none()
        );
        assert!(seen.lock().unwrap().is_empty());

        let err = pricer
            .price_rare(&item, RareOptions::default())
            .await
            .unwrap_err();
        assert!(matches!(err, Error::NoListings), "{err}");

        let search = pricer
            .editable_search(&item, RareOptions::default())
            .expect("the search that found nothing is editable");
        assert!(search.skipped.is_empty());
        // The UI reads the skipped lines as `skipped_mods`.
        let json = serde_json::to_value(&search).unwrap();
        assert_eq!(json["skipped_mods"], serde_json::json!([]));
        assert!(json["filters"]["stats"].is_array());
        assert!(search.filters.stats.iter().all(|s| s.enabled));
        let life = search
            .filters
            .stats
            .iter()
            .find(|s| s.id == "pseudo.pseudo_total_life")
            .unwrap();
        assert_eq!((life.min, life.max), (Some(61.0), Some(75.0)));
        // Same filters the hotkey search used: stats GET + one search, nothing more.
        assert_eq!(seen.lock().unwrap().len(), 2);

        // Loosened search that still finds nothing: NoListings again (the app keeps the
        // editor with the edited filters).
        let mut loosened = search.filters.clone();
        loosened
            .stats
            .retain(|s| s.id == "pseudo.pseudo_total_life");
        let err = pricer
            .search_rare(&loosened, RareOptions::default())
            .await
            .unwrap_err();
        assert!(matches!(err, Error::NoListings), "{err}");
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 3);
        assert!(
            seen[0].starts_with("GET /api/trade2/data/stats"),
            "{seen:?}"
        );
        assert!(seen[1].starts_with("POST /api/trade2/search/poe2/Standard"));
        assert!(seen[2].starts_with("POST /api/trade2/search/poe2/Standard"));
    }

    #[tokio::test]
    async fn listings_load_ten_at_a_time_and_reuse_the_search() {
        let stats = include_str!("../../tests/fixtures/trade_stats.json").to_string();
        let search = include_str!("../../tests/fixtures/trade_search.json").to_string();
        let fetch = include_str!("../../tests/fixtures/trade_fetch.json").to_string();
        let more = r#"{"result":[{"id":"x1","listing":{"price":{"amount":3,"currency":"divine"},"whisper":"@seller Hi, I would like to buy your item"},"item":{"explicitMods":["+9 to [Strength|Strength]"]}},null]}"#.to_string();
        let (url, seen) = serve(vec![
            ("200 OK", stats),
            ("200 OK", search),
            ("200 OK", fetch),
            ("200 OK", more),
        ]);
        let pricer = offline_pricer(&url);
        let item = item_parser::parse(RING).unwrap();

        let page = pricer
            .listings(RareSearch::Item(&item), RareOptions::default())
            .await
            .unwrap();
        assert_eq!(page.listings.len(), 10);
        assert!(page.has_more);
        assert!(page.total >= 12);
        assert!(page.url.contains("/trade2/search/poe2/Standard/"));
        assert!(page.filters.is_some());

        // The quote of the same search reuses the fetch: no new request.
        let quote = pricer
            .price_rare(&item, RareOptions::default())
            .await
            .unwrap();
        assert_eq!(quote.volume, Some(8));
        assert_eq!(seen.lock().unwrap().len(), 3);

        let page = pricer
            .more_listings(&page.search_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(page.listings.len(), 11);
        assert!(!page.has_more);
        let added = page.listings.last().unwrap();
        assert_eq!(
            pricer.whisper(&page.search_id, &added.id).as_deref(),
            Some("@seller Hi, I would like to buy your item")
        );
        assert_eq!(pricer.whisper(&page.search_id, "unknown"), None);
        assert_eq!(
            pricer.trade_page_url(&page.search_id).as_deref(),
            Some(page.url.as_str())
        );
        assert!(pricer.more_listings("expired").await.unwrap().is_none());

        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 4);
        assert!(seen[2].starts_with("GET /api/trade2/fetch/"));
        assert!(seen[3].starts_with("GET /api/trade2/fetch/"));
    }

    const RUBY: &str = "Item Class: Jewels\nRarity: Magic\nHaemorrhaging Ruby\n--------\nItem Level: 81\n--------\n10% increased Physical Damage";
    const ITEMS: &str = r#"{"result":[
        {"id":"jewel","label":"Jewels","entries":[{"type":"Ruby"},{"type":"Sapphire"}]},
        {"id":"currency","label":"Currency","entries":[{"type":"Haemorrhaging Ruby"}]}
    ]}"#;

    /// `data/items` is downloaded once, on the first search of a magic item that needs it,
    /// and then kept: the next magic item and the item view use it without a request. A
    /// rare never asks for it.
    #[tokio::test]
    async fn the_base_list_is_loaded_once_on_first_need() {
        let stats = include_str!("../../tests/fixtures/trade_stats.json").to_string();
        let search = include_str!("../../tests/fixtures/trade_search.json").to_string();
        let fetch = include_str!("../../tests/fixtures/trade_fetch.json").to_string();
        let (url, seen) = serve(vec![
            ("200 OK", stats),
            ("200 OK", search.clone()),
            ("200 OK", fetch.clone()),
            ("200 OK", ITEMS.to_string()),
            ("200 OK", search),
            ("200 OK", fetch),
        ]);
        let pricer = offline_pricer(&url);

        // A rare: stats, search, fetch; no item list.
        pricer
            .price_rare(&item_parser::parse(RING).unwrap(), RareOptions::default())
            .await
            .unwrap();
        let mut ruby = item_parser::parse(RUBY).unwrap();
        // Nothing in memory yet: the item view keeps the line, no request.
        assert!(!pricer.resolve_base(&mut ruby));
        assert_eq!(seen.lock().unwrap().len(), 3);

        let quote = pricer
            .price_rare(&ruby, RareOptions::default())
            .await
            .unwrap();
        let filters = quote.filters.unwrap();
        assert_eq!(filters.base_type.as_deref(), Some("Ruby"));
        assert_eq!(filters.rarity, crate::TradeRarity::Magic);
        {
            let seen = seen.lock().unwrap();
            assert_eq!(seen.len(), 6, "{seen:?}");
            assert!(
                seen[3].starts_with("GET /api/trade2/data/items"),
                "{seen:?}"
            );
        }

        // Kept: the item view and the editable search split it with no request.
        assert!(pricer.resolve_base(&mut ruby));
        assert_eq!(ruby.base_type, "Ruby");
        assert_eq!(ruby.name.as_deref(), Some("Haemorrhaging Ruby"));
        let again = item_parser::parse(RUBY).unwrap();
        let search = pricer
            .editable_search(&again, RareOptions::default())
            .unwrap();
        assert_eq!(search.filters.base_type.as_deref(), Some("Ruby"));
        assert_eq!(seen.lock().unwrap().len(), 6);
    }

    /// Without the list (here the trade site fails it), the magic item is searched as it
    /// was before: by its mods, no type.
    #[tokio::test]
    async fn no_base_list_searches_without_a_type() {
        let stats = include_str!("../../tests/fixtures/trade_stats.json").to_string();
        let search = include_str!("../../tests/fixtures/trade_search.json").to_string();
        let fetch = include_str!("../../tests/fixtures/trade_fetch.json").to_string();
        let (url, seen) = serve(vec![
            ("200 OK", stats),
            ("503 Service Unavailable", "{}".to_string()),
            ("200 OK", search),
            ("200 OK", fetch),
        ]);
        let pricer = offline_pricer(&url);
        let ruby = item_parser::parse(RUBY).unwrap();
        let quote = pricer
            .price_rare(&ruby, RareOptions::default())
            .await
            .unwrap();
        assert_eq!(quote.filters.unwrap().base_type, None);
        assert_eq!(seen.lock().unwrap().len(), 4);
    }

    #[test]
    fn editable_search_only_for_trade_priced_items() {
        let pricer = offline_pricer("http://127.0.0.1:9");
        let currency = item_parser::parse(
            "Item Class: Stackable Currency\nRarity: Currency\nDivine Orb\n--------\nStack Size: 1/20",
        )
        .unwrap();
        assert!(
            pricer
                .editable_search(&currency, RareOptions::default())
                .is_none()
        );
    }

    /// Hits the real trade API: one stats GET, one search, one fetch.
    /// Run with `cargo test -p pricing -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn live_trade() {
        let pricer = Pricer::new(Config::default());
        let item = item_parser::parse(
            "Item Class: Rings\nRarity: Rare\nGrim Coil\nSapphire Ring\n--------\nItem Level: 81\n--------\n+24% to Cold Resistance (implicit)\n--------\n+68 to maximum Life\n+31% to Fire Resistance",
        )
        .unwrap();
        let q = pricer
            .price_rare(&item, RareOptions::default())
            .await
            .unwrap();
        assert_eq!(q.source, "trade");
        assert!(q.value > 0.0);
        assert!(q.low.unwrap() <= q.high.unwrap());
        assert!(q.source_url.unwrap().contains("/trade2/search/poe2/"));
    }

    /// The bug report's item, magic Gauze Wraps with added physical damage and attack
    /// speed, against the real trade API in Conquerors of Wraeclast: one stats GET, one search, one
    /// fetch. A simple item like this one must find listings. Rate-limited and needs the
    /// trade site: `cargo test -p pricing live_magic_gloves -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn live_magic_gloves() {
        let pricer = Pricer::new(Config {
            league: Some("Conquerors of Wraeclast".into()),
            ..Config::default()
        });
        let text = std::fs::read_to_string(format!(
            "{}/../item_parser/tests/fixtures/magic_gloves_advanced.txt",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        let item = item_parser::parse(&text).unwrap();
        assert_eq!(item.base_type, "Gauze Wraps");
        let q = pricer
            .price_rare(&item, RareOptions::default())
            .await
            .unwrap();
        assert_eq!(q.source, "trade");
        assert!(q.volume.unwrap_or(0) > 0, "{q:?}");
        assert!(q.skipped_mods.is_empty(), "{:?}", q.skipped_mods);
    }

    /// Every id in the live stat list must pass the edit rules, or edited searches with
    /// it would be refused. Run with `cargo test -p pricing -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn live_stat_ids_pass_validation() {
        let config = Config::default();
        let res: StatsResponse = reqwest::Client::builder()
            .user_agent(&config.user_agent)
            .build()
            .unwrap()
            .get(format!("{}/api/trade2/data/stats", config.trade_url))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        let bad: Vec<String> = res
            .result
            .iter()
            .flat_map(|g| &g.entries)
            .map(|e| e.id.clone())
            .filter(|id| !crate::filters::valid_id(id))
            .collect();
        assert!(bad.is_empty(), "ids rejected by valid_id: {bad:?}");
    }

    fn ring_filters() -> crate::TradeFilters {
        use crate::{RangeFilter, StatFilter, ToggleFilter, TradeFilters, TradeRarity};
        let off = RangeFilter {
            enabled: false,
            min: None,
            max: None,
        };
        TradeFilters {
            stats: vec![StatFilter {
                id: "pseudo.pseudo_total_life".into(),
                label: "+# total maximum Life".into(),
                enabled: true,
                value: Some(68.0),
                min: Some(60.0),
                max: None,
            }],
            item_level: off,
            quality: off,
            required_level: crate::filters::RangeFilter::default(),
            corrupted: ToggleFilter {
                enabled: false,
                value: false,
            },
            category: Some("accessory.ring".into()),
            rarity: TradeRarity::Nonunique,
            base_type: None,
            name: None,
            groups: Vec::new(),
        }
    }

    /// One edited search against a fake trade site that answers every request with
    /// `status` and `body`.
    async fn search_with_answer(status: u16, body: &'static str) -> (Error, String) {
        let server = crate::test_server::TestServer::start(move |_, _| (status, body.into()));
        let source = TradeSource::new(&server.url, "exiled-test", Duration::from_secs(60));
        let filters = ring_filters();
        let err = source
            .quote_inner(RareRequest {
                search: RareSearch::Filters(&filters),
                league: "Dawn",
                rates: None,
                options: RareOptions::default(),
            })
            .await
            .unwrap_err();
        (err, server.url)
    }

    #[tokio::test]
    async fn trade_down_says_so_without_the_url() {
        for (status, body, reason) in [
            (503, "{}", "HTTP 503"),
            (502, "<html>bad gateway</html>", "HTTP 502"),
            (
                200,
                "<html>maintenance</html>",
                "a web page instead of data",
            ),
            (200, "{\"unrelated\": true}", "unexpected answer"),
        ] {
            let (err, url) = search_with_answer(status, body).await;
            assert!(
                matches!(&err, Error::TradeUnavailable(r) if r == reason),
                "{err:?}"
            );
            let message = err.to_string();
            assert!(
                message.starts_with("the trade site is unavailable right now")
                    && !message.contains(&url),
                "{message}"
            );
        }
    }

    #[tokio::test]
    async fn unknown_league_points_at_the_setting() {
        let (err, _) =
            search_with_answer(400, r#"{"error":{"code":2,"message":"Unknown league"}}"#).await;
        assert!(
            matches!(&err, Error::TradeUnknownLeague(l) if l == "Dawn"),
            "{err:?}"
        );
        assert!(err.to_string().contains("Settings"));

        let (err, _) = search_with_answer(404, "{}").await;
        assert!(
            matches!(&err, Error::TradeUnknownLeague(l) if l == "Dawn"),
            "{err:?}"
        );

        // Other rejections keep the API's message.
        let (err, _) =
            search_with_answer(400, r#"{"error":{"code":2,"message":"Invalid query"}}"#).await;
        assert!(
            matches!(&err, Error::Rejected(m) if m == "Invalid query"),
            "{err:?}"
        );
    }

    #[test]
    fn rate_limit_wait_rounds_up() {
        match rate_limited(Duration::from_millis(1500)) {
            Error::RateLimited { wait_secs } => assert_eq!(wait_secs, 2),
            e => panic!("unexpected {e}"),
        }
    }
}

#[cfg(test)]
mod static_tests {
    use super::*;

    /// A synthetic response in the shape of the trade site's static data (no real data).
    const FIXTURE: &str = r#"{"result":[
        {"id":"currency","entries":[
            {"id":"synthetic-orb","text":"Synthetic Orb","image":"/image/Synthetic/Orb.png"},
            {"id":"no-art","text":"No Art"}]},
        {"id":"essences","entries":[
            {"id":"absolute","text":"Absolute Essence","image":"https://evil.test/a.png"},
            {"id":"blank","text":"","image":"/image/Synthetic/Blank.png"}]}
    ]}"#;

    #[test]
    fn relative_art_paths_go_on_the_cdn_and_the_rest_is_left_out() {
        let response: StaticResponse = serde_json::from_str(FIXTURE).expect("fixture");
        let icons = icons_of_static(&response);
        assert_eq!(icons.len(), 1);
        assert_eq!(
            icons.get("Synthetic Orb").map(String::as_str),
            Some("https://web.poecdn.com/image/Synthetic/Orb.png")
        );
    }
}

#[cfg(test)]
mod league_tests {
    use super::*;

    const LEAGUES: &str = include_str!("../../tests/fixtures/trade_leagues.json");

    fn parse(body: &str) -> Vec<String> {
        leagues_of(serde_json::from_str(body).unwrap())
    }

    #[test]
    fn the_real_league_list_is_read_in_order() {
        assert_eq!(
            parse(LEAGUES),
            vec![
                "Conquerors of Wraeclast",
                "HC Conquerors of Wraeclast",
                "Standard",
                "Hardcore",
            ]
        );
    }

    #[test]
    fn other_realms_ssf_private_and_repeats_are_left_out() {
        let body = r#"{"result":[
            {"id":"Conquerors of Wraeclast","realm":"poe2","text":"Conquerors of Wraeclast"},
            {"id":"Mercenaries","realm":"pc","text":"Mercenaries"},
            {"id":"SSF Conquerors of Wraeclast","realm":"poe2","text":"SSF Conquerors of Wraeclast"},
            {"id":"HC SSF Conquerors of Wraeclast","realm":"poe2","text":"HC SSF Conquerors of Wraeclast"},
            {"id":"My Race (PL12345)","realm":"poe2","text":"My Race (PL12345)"},
            {"id":"conquerors of wraeclast","realm":"poe2","text":"conquerors of wraeclast"},
            {"id":"  ","realm":"poe2","text":""},
            {"id":"Standard","text":"Standard"}
        ]}"#;
        assert_eq!(parse(body), vec!["Conquerors of Wraeclast", "Standard"]);
    }

    #[tokio::test]
    async fn one_request_and_a_backoff_after_a_failure() {
        let server = crate::test_server::TestServer::start(|_, path| match path {
            "/api/trade2/data/leagues" => (200, LEAGUES.into()),
            _ => (404, "{}".into()),
        });
        let source = TradeSource::new(&server.url, "exiled-test", Duration::from_secs(60));
        assert_eq!(source.leagues().await.unwrap().len(), 4);
        assert_eq!(server.count("/api/trade2/data/leagues"), 1);

        let down = crate::test_server::TestServer::start(|_, _| (503, "{}".into()));
        let source = TradeSource::new(&down.url, "exiled-test", Duration::from_secs(60));
        assert!(matches!(
            source.leagues().await,
            Err(Error::TradeUnavailable(_))
        ));
        assert!(
            matches!(source.leagues().await, Err(Error::Cooldown { .. })),
            "not asked again right after a failure"
        );
        assert_eq!(down.requests().len(), 1);

        // A failed league list never holds back the stat list a rare's price check needs.
        let stats = include_str!("../../tests/fixtures/trade_stats.json");
        let leagues_down = crate::test_server::TestServer::start(move |_, path| match path {
            "/api/trade2/data/stats" => (200, stats.into()),
            _ => (503, "{}".into()),
        });
        let source = TradeSource::new(&leagues_down.url, "exiled-test", Duration::from_secs(60));
        assert!(source.leagues().await.is_err());
        assert!(source.stat_index().await.is_ok());
        assert_eq!(leagues_down.count("/api/trade2/data/stats"), 1);

        let html = crate::test_server::TestServer::start(|_, _| (200, "<html>".into()));
        let source = TradeSource::new(&html.url, "exiled-test", Duration::from_secs(60));
        assert!(matches!(
            source.leagues().await,
            Err(Error::TradeUnavailable(_))
        ));
        let empty = crate::test_server::TestServer::start(|_, _| (200, r#"{"result":[]}"#.into()));
        let source = TradeSource::new(&empty.url, "exiled-test", Duration::from_secs(60));
        assert!(source.leagues().await.is_err(), "an empty list is no list");
    }

    /// `cargo test -p pricing -- --ignored live_trade_leagues --nocapture` prints the list.
    #[tokio::test]
    #[ignore]
    async fn live_trade_leagues() {
        let config = crate::Config::default();
        let source = TradeSource::new(
            &config.trade_url,
            &config.user_agent,
            config.trade_cache_ttl,
        );
        let list = source
            .leagues()
            .await
            .expect("the trade site lists leagues");
        eprintln!("trade2 leagues: {list:?}");
        assert!(list.iter().any(|l| l == "Standard"));
    }
}
