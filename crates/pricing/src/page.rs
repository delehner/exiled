//! The listings the trade search returned, as the item view shows them.
//!
//! Plain data for the UI: the price as the seller listed it, the seller's status when the
//! API gives one, the listed mods and the whisper text. Nothing here sends anything to the
//! game; the whisper is only text the player copies with a click.

use serde::Serialize;

use crate::TradeFilters;

/// A seller's presence, from the `account.online` object of a fetched listing. The API
/// sends `null` for a seller who is offline, so "no status" is shown as nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SellerStatus {
    Online,
    Afk,
}

/// One mod line of a listed item.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ListedMod {
    /// `implicit`, `explicit`, `fractured`, `rune`, `enchant` or `crafted`.
    pub kind: &'static str,
    /// The line without the trade site's `[Tag|Text]` markup.
    pub text: String,
}

/// One trade listing.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TradeListing {
    pub id: String,
    pub amount: f64,
    /// The trade currency id (e.g. `divine`).
    pub currency: String,
    /// The currency's name when it is a known one (e.g. "Divine Orb").
    pub currency_name: Option<String>,
    /// When the seller listed it (UTC, as the API sends it); `None` when missing.
    pub indexed: Option<String>,
    pub seller_status: Option<SellerStatus>,
    pub item_level: Option<u32>,
    pub mods: Vec<ListedMod>,
    /// Whether the API gave a whisper text for this listing ("Copy whisper").
    pub can_whisper: bool,
    #[serde(skip)]
    pub whisper: Option<String>,
    /// An instant buyout listing (the trade site shows "Travel to Hideout" for it, which
    /// needs the player's logged-in session there: the overlay only opens that page).
    pub instant_buyout: bool,
}

/// A page of listings of one search, cheapest first (the search sorts by price). More are
/// fetched by [`crate::Pricer::more_listings`], ten at a time.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ListingsPage {
    pub league: String,
    /// The search id of the trade site; the key of "Load more", "Copy whisper" and
    /// "Open on trade site".
    pub search_id: String,
    /// How many listings the search matched.
    pub total: u32,
    pub listings: Vec<TradeListing>,
    /// Whether the search has more listings to fetch.
    pub has_more: bool,
    /// The official trade site page of this exact search.
    pub url: String,
    /// The filters of the search, to show which mods matched.
    pub filters: Option<TradeFilters>,
    /// Mod lines left out of the search because no trade stat matched them.
    pub skipped_mods: Vec<String>,
    #[serde(skip)]
    pub(crate) ids: Vec<String>,
    /// How many of `ids` were fetched (listings without a price are dropped from
    /// `listings` but still count here).
    #[serde(skip)]
    pub(crate) fetched: usize,
}
