<script lang="ts">
  import Hint from "./Hint.svelte";
  import { listen } from "@tauri-apps/api/event";
  import { t } from "./i18n/index.svelte";
  import { reasonText } from "./i18n/errors";
  import { GAME_LANGUAGE_NAMES, slotName } from "./i18n/names";
  import { navigate } from "./nav.svelte";
  import { hub, checkPrice, loadDefaultSearch, loadListings, searchedAgain } from "./itemHubStore.svelte";
  import { isEdited, shownQuote } from "./searchResult";
  import { invoke } from "@tauri-apps/api/core";
  import type { CheckEvent, HubAction, Item, ItemKind, KindInfo, Quote, Rarity, Settings } from "./types";
  import LucideIcon from "./ui/LucideIcon.svelte";
  import KindActions from "./KindActions.svelte";
  import GameIcon from "./GameIcon.svelte";
  import PriceHero from "./PriceHero.svelte";
  import PricePin from "./PricePin.svelte";
  import Money from "./Money.svelte";
  import Verdict from "./price/Verdict.svelte";
  import ListingsList from "./ListingsList.svelte";
  import TradeFilterEditor from "./TradeFilterEditor.svelte";
  import WealthStack from "./WealthStack.svelte";
  import { gear } from "./gear.svelte";

  // The Preço result (change overlay-ia-personagem-hub, B.1–B.3): what the price-check hotkey
  // copied, its price, the verdict for the build and what to do with it. The hotkey only
  // selects the item; each action below is a click (or, when the player turned it on in the
  // settings, runs with the press). Buying never touches the game: "Copy whisper" and "Open on
  // trade site" are the only buy actions, and the player pastes the whisper in the game's chat.
  //
  // `stored`: a result reopened from "Recentes". Rust keeps only the last press (`last_check`),
  // so everything that reads it (filters, listings, price, craft, buy, compare, use, the
  // assistant, the verdict, Wealth) is off here, with the "press F2 again" hint.
  let {
    check,
    settings,
    clickThrough,
    compareSlots,
    onsettings,
    onopensettings,
    askPrompt,
    stored = false,
  }: {
    check: Extract<CheckEvent, { item: Item }>;
    settings: Settings;
    clickThrough: boolean;
    /** Slots of the build the item can be compared to. */
    compareSlots: string[];
    onsettings: (s: Settings) => void;
    onopensettings: () => void;
    askPrompt: string;
    stored?: boolean;
  } = $props();

  const CRAFTABLE: Rarity[] = ["normal", "magic", "rare"];
  const TRADED: Rarity[] = ["normal", "magic", "rare", "unique"];

  const item = $derived(check.item);
  // A unique's poe2scout price by name: a floor next to the price of this copy, never its price.
  const basePrice = $derived<Quote | null>(
    check.status === "priced" || check.status === "no_price" ? (check.base_price ?? null) : null,
  );

  // F2 only copies items: what kind this one is decides which actions the view offers.
  let info = $state<KindInfo | null>(null);
  $effect(() => {
    const it = item;
    invoke<KindInfo>("classify_item", { item: it })
      .then((i) => (info = i))
      .catch(() => (info = null));
  });
  const can = (a: HubAction) => info?.actions.includes(a) ?? false;
  const KIND_KEY: Record<ItemKind, `kind.${string}`> = {
    gear: "kind.gear", flask: "kind.flask", charm: "kind.charm", jewel: "kind.jewel", currency: "kind.currency",
    omen: "kind.omen", rune: "kind.rune", soul_core: "kind.soulCore", skill_gem: "kind.skillGem", support_gem: "kind.supportGem",
    waystone: "kind.waystone", tablet: "kind.tablet", relic: "kind.relic", key: "kind.key", logbook: "kind.logbook",
    quest: "kind.quest", unknown: "kind.unknown",
  };
  // One result at a time: the last search that found nothing hides any earlier price, so
  // the price, its confidence and the listings never come from different searches.
  const empty = $derived(!stored && hub.error === "no_listings");
  const quote = $derived<Quote | null>(
    stored ? (check.status === "priced" ? check.quote : null) : shownQuote(hub, check.status === "priced" ? check.quote : null),
  );
  // A stored item's own search only: `hub` belongs to the last press.
  const search = $derived(
    (stored ? null : hub.defaultSearch) ??
      (check.status === "priced" ? check.quote.filters && { filters: check.quote.filters, skipped_mods: check.quote.skipped_mods } : null) ??
      (check.status === "no_price" ? check.search : null),
  );
  const skipped = $derived(!stored && hub.edited ? [] : (search?.skipped_mods ?? []));
  const tradable = $derived(TRADED.includes(item.rarity));
  const craftable = $derived(CRAFTABLE.includes(item.rarity));
  const lookingUp = $derived(!stored && hub.pricing && check.status === "parsed");
  let nowMs = $state(Date.now());
  const waiting = $derived(Math.max(0, Math.ceil((hub.waitUntil - nowMs) / 1000)));
  $effect(() => {
    if (hub.waitUntil <= Date.now()) return;
    const timer = setInterval(() => {
      nowMs = Date.now();
      if (nowMs >= hub.waitUntil) clearInterval(timer);
    }, 250);
    return () => clearInterval(timer);
  });

  // A price check waiting for the trade rate limit (`trade-wait`, seconds left; 0 = over):
  // said with a countdown instead of an error (B3; the backend queues it, Pricer::queued).
  let tradeWaitUntil = $state(0);
  const tradeWaiting = $derived(Math.max(0, Math.ceil((tradeWaitUntil - nowMs) / 1000)));
  $effect(() => {
    const unlisten = listen<number>("trade-wait", (e) => {
      tradeWaitUntil = e.payload > 0 ? Date.now() + e.payload * 1000 : 0;
      nowMs = Date.now();
    });
    return () => void unlisten.then((f) => f());
  });
  $effect(() => {
    if (tradeWaitUntil <= Date.now()) return;
    const timer = setInterval(() => {
      nowMs = Date.now();
      if (nowMs >= tradeWaitUntil) clearInterval(timer);
    }, 250);
    return () => clearInterval(timer);
  });

  /** Listing prices in the quote's unit, for the dots of the range bar (only when they share it). */
  const points = $derived.by(() => {
    if (stored || !quote || !hub.page) return [];
    const same = hub.page.listings.every((l) => (l.currency_name ?? l.currency) === quote.unit);
    return same ? hub.page.listings.map((l) => l.amount) : [];
  });

  const canAct = $derived(!stored && !clickThrough && waiting === 0);
  /** The (i) panel: mods, where the price comes from, what the actions do. */
  let details = $state(false);

  function toggleFilters() {
    if (stored) return;
    if (hub.panel === "filters") {
      hub.panel = "none";
      return;
    }
    hub.panel = "filters";
    if (!search) loadDefaultSearch();
  }

  function showListings(panel: "listings" | "buy") {
    if (stored) return;
    if (hub.panel === panel && hub.page) {
      hub.panel = "none";
      return;
    }
    if (hub.page) hub.panel = panel;
    else loadListings(panel);
  }

  /** How many listings "Ver anúncios" opens: the loaded page's, else the median's. */
  const listingCount = $derived(
    !stored && hub.page ? hub.page.listings.length : quote?.source === "trade" ? (quote.volume ?? null) : null,
  );
  /** The one primary button: the listings, or the price while there is none yet. */
  const primary = $derived<"listings" | "price" | null>(
    lookingUp ? null : can("listings") ? "listings" : can("price") && !quote ? "price" : null,
  );
  const pressKey = $derived(settings.hotkeys.price_check ?? "F2");
  const offHint = $derived(stored ? t("price.stored.off", { key: pressKey }) : undefined);

  const TIER_COLOR = ["", "t1", "t2", "t3", "t4", "t5"];
  const tierClass = (n: number) => TIER_COLOR[Math.min(Math.max(n, 1), 5)];
  const isSkipped = (text: string) => skipped.some((s) => s === text || s.includes(text));
</script>

<section class="hub {item.rarity}" aria-label={t("app.price.section")}>
  <header class="head">
    {#if quote?.icon}<GameIcon url={quote.icon} alt={t("icon.item")} size="48px" />{/if}
    <div class="id">
      <h2 class="name">{item.name ?? item.base_type}</h2>
      <p class="badges">
        {#if item.name}<span class="x-badge">{item.base_type}</span>{/if}
        {#if info && info.kind !== "gear"}<span class="x-badge">{t(KIND_KEY[info.kind] as never)}</span>{/if}
        {#if item.item_level}<span class="x-badge">{t("price.ilvl", { level: item.item_level })}</span>{/if}
        {#if item.stack_size}<span class="x-badge">{t("app.item.stack", { current: item.stack_size.current, max: item.stack_size.max })}</span>{/if}
        {#if item.corrupted}<span class="x-badge red">{t("app.item.corrupted")}</span>{/if}
        {#if item.language && item.language !== "en"}<span class="x-badge" title={t("app.item.languageHint")}>{t("app.item.language", { language: GAME_LANGUAGE_NAMES[item.language] })}</span>{/if}
        {#if gear.press && !stored}<span class="x-badge {gear.press.status === 'saved' ? 'good' : 'amber'}" data-testid="gear-saved">{gear.press.status === "saved" ? t("hub.gearSaved", { slot: slotName(gear.press.slot) }) : t("hub.gearNoCharacter")}</span>{/if}
      </p>
    </div>
    <button class="ib" type="button" aria-expanded={details} aria-controls="hub-details" aria-label={t("hub.more")} title={t("hub.more")} onclick={() => (details = !details)}
      ><LucideIcon name="info" size={22} /></button
    >
  </header>

  {#if stored}
    <p class="stored" role="status" data-testid="price-stored"><LucideIcon name="lock" size={18} /> {t("price.stored.hint", { key: pressKey })}</p>
  {/if}

  {#if !stored && check.status === "parsed" && tradeWaiting > 0}
    <p class="muted" role="status" data-testid="trade-wait">{t("trade.waiting", { seconds: tradeWaiting })}</p>
  {:else if lookingUp}
    <p class="muted" role="status">{t("app.price.lookingUp")}</p>
  {:else if quote}
    <PriceHero {quote} {points} edited={!stored && isEdited(hub)} stack={item.stack_size?.current ?? 1} stackable={!!item.stack_size}>
      {#snippet extra()}{#if !stored && item.rarity === "currency" && quote.source !== "trade"}<PricePin name={item.base_type} {quote} />{/if}{/snippet}
    </PriceHero>
  {:else if empty}
    <div class="x-card none" role="status">
      <p>{t("quote.noListings")}</p>
      {#if hub.panel !== "filters" && can("filters")}<button class="x-chip" disabled={!tradable} onclick={toggleFilters}><LucideIcon name="funnel" size={18} />{t("quote.relax")}</button>{/if}
    </div>
  {:else if check.status === "no_price" && check.reason === "trade_disabled"}
    <div class="x-card none">
      <p>{t("app.price.tradeOff")}</p>
      <button class="x-chip" onclick={onopensettings}><LucideIcon name="settings" size={18} />{t("app.openSettings")}</button>
    </div>
  {:else if check.status === "no_price"}
    <div class="x-card none">
      <p>{reasonText(check.reason, check.code)}</p>
      {#if (check.code?.code === "no_listings" || check.code?.code === "no_matching_mods") && search && hub.panel !== "filters" && can("filters")}<button class="x-chip" disabled={!tradable} onclick={toggleFilters}><LucideIcon name="funnel" size={18} />{t("quote.relax")}</button>{/if}
    </div>
  {:else}
    <p class="muted">{t("hub.selected")}</p>
  {/if}

  {#if !stored && hub.error && !empty}
    <p class="error" role="alert">{hub.error}</p>
  {/if}
  {#if !stored && waiting > 0}<p class="muted" role="status">{t("trade.rateLimit", { seconds: waiting })}</p>{/if}

  {#if !stored}<Verdict {check} />{/if}

  {#if !stored && skipped.length && can("filters")}
    <div class="skip" role="note">
      <LucideIcon name="triangle-alert" size={20} />
      <span class="grow" title={t("hub.skipped.why", { mods: skipped.join("; ") })}>{t("price.skipped", { count: skipped.length })}</span>
      <button class="x-chip" type="button" disabled={!tradable} aria-pressed={hub.panel === "filters"} onclick={toggleFilters}>{t("price.include")}</button>
    </div>
  {/if}

  {#if primary === "listings"}
    <button
      class="x-btn"
      type="button"
      data-testid="price-listings"
      disabled={!canAct || !tradable}
      title={offHint}
      aria-pressed={hub.panel === "listings"}
      aria-busy={hub.loading && hub.panel === "listings"}
      onclick={() => showListings("listings")}
    >
      <LucideIcon name="list" size={22} />
      {listingCount !== null ? t("price.listingsCount", { count: listingCount }) : t("price.listings")}
    </button>
  {:else if primary === "price"}
    <button class="x-btn" type="button" disabled={!canAct || hub.pricing} title={offHint} aria-busy={hub.pricing} onclick={checkPrice}>
      <LucideIcon name="coins" size={22} />{t("price.check")}
    </button>
  {/if}

  <nav class="acts" aria-label={t("app.itemActions")}>
    {#if can("filters")}<button class="x-chip" type="button" disabled={stored || !tradable} title={offHint} aria-pressed={hub.panel === "filters"} onclick={toggleFilters}
      ><LucideIcon name="funnel" size={18} />{t("hub.act.filters")}</button
    >{/if}
    {#if can("craft")}<button
      class="x-chip"
      type="button"
      disabled={stored || !craftable}
      title={offHint}
      onclick={() => navigate({ view: "craft", target: { kind: "last_checked" } })}
      ><LucideIcon name="hammer" size={18} />{t("price.craft")}</button
    >{/if}
    {#each compareSlots as slot (slot)}
      <button class="x-chip" type="button" disabled={stored} title={offHint} onclick={() => navigate({ view: "upgrades", slot, compare: { kind: "last_checked" } })}
        ><LucideIcon name="arrow-left-right" size={18} />{t("price.compare", { slot: slotName(slot) })}</button
      >
    {/each}
  </nav>

  {#if !stored}
    {#if hub.panel === "filters"}
      {#if search}
        {#key search}
          <TradeFilterEditor
            initial={search.filters}
            {clickThrough}
            open={true}
            onquote={(q, searched, changed, seq) => searchedAgain(seq, q, searched, changed)}
            onnolistings={(searched, changed, seq) => searchedAgain(seq, null, searched, changed)}
            onsearch={() => {
              hub.error = null;
              return hub.seq;
            }}
          />
        {/key}
      {:else if hub.loading}
        <p class="muted" role="status">{t("common.loading")}</p>
      {/if}
    {:else if (hub.panel === "listings" || hub.panel === "buy") && hub.page}
      <ListingsList bind:page={hub.page} {clickThrough} buy={hub.panel === "buy"} />
    {:else if hub.loading}
      <p class="muted" role="status">{t("common.loading")}</p>
    {/if}

    {#if info}<KindActions {item} {info} {clickThrough} />{/if}

    {#if can("update_wealth")}<WealthStack {item} {settings} {clickThrough} {onsettings} />{/if}
  {/if}

  <div class="acts more">
    {#if can("price") && primary !== "price"}<button class="x-chip" type="button" disabled={!canAct || hub.pricing} title={offHint} aria-busy={hub.pricing} onclick={checkPrice}
      ><LucideIcon name="refresh-cw" size={18} />{t("price.recheck")}</button
    >{/if}
    {#if can("buy")}<button class="x-chip" type="button" disabled={!canAct || !tradable} title={offHint} aria-pressed={hub.panel === "buy"} onclick={() => showListings("buy")}
      ><LucideIcon name="shopping-cart" size={18} />{t("hub.act.buy")}</button
    >{/if}
    <!-- Pre-fills the question; the assistant runs only when the player clicks Send. -->
    <button class="x-chip" type="button" disabled={stored} title={offHint} onclick={() => navigate({ view: "agent", prompt: askPrompt })}
      ><LucideIcon name="bot" size={18} />{t("price.ask")}</button
    >
  </div>

  {#if details}
    <div class="x-card details" id="hub-details">
      {#if basePrice}
        <p class="base">{t("quote.uniqueBase")}: <Money amount={basePrice.value} unit={basePrice.unit} /> <Hint tip={t("quote.uniqueBaseTip")} /></p>
      {/if}
      {#if item.item_class}<p class="x-sec">{item.item_class}</p>{/if}
      {#if item.modifiers.length}
        <ul class="mods" aria-label={t("app.modifiers")}>
          {#each item.modifiers as mod}
            {#each mod.lines as line}
              <li class={mod.kind} class:off={isSkipped(line.text)}>
                {#if mod.tier}
                  <span class="tier {tierClass(mod.tier)}" role="img" aria-label={t("hub.tier", { tier: mod.tier })}>
                    <b>T{mod.tier}</b>
                    <i aria-hidden="true">{#each Array(5) as _, i}<u class:on={i < 6 - Math.min(mod.tier, 5)}></u>{/each}</i>
                  </span>
                {:else}
                  <span class="tier none" aria-hidden="true"><b>·</b></span>
                {/if}
                <span class="t">{line.text}</span>
              </li>
            {/each}
          {/each}
        </ul>
      {/if}
      {#if skipped.length}<p class="x-sec">{t("hub.skipped.why", { mods: skipped.join("; ") })}</p>{/if}
      <p class="x-sec">{t("hub.acts.note")} {t("hub.acts.explain")}</p>
    </div>
  {/if}
</section>

<style>
  .hub {
    display: grid;
    gap: var(--gap-3);
    margin: 0 0 var(--gap-4);
  }
  .hub.rare { --rarity: var(--r-rare); }
  .hub.unique { --rarity: var(--r-unique); }
  .hub.magic { --rarity: var(--r-magic); }
  .hub.currency { --rarity: var(--r-currency); }
  .head {
    display: flex;
    align-items: flex-start;
    gap: var(--gap-3);
  }
  .id {
    flex: 1;
    min-width: 0;
  }
  .name {
    margin: 0 0 var(--gap-2);
    padding: 0;
    font-size: var(--fs-title);
    letter-spacing: 0.04em;
    color: var(--rarity, var(--primary-strong));
    background: none;
    overflow-wrap: anywhere;
  }
  .badges {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin: 0;
  }
  .ib {
    flex: none;
    width: var(--tap);
    height: var(--tap);
    padding: 0;
    color: var(--text-2);
    background: none;
    border-color: transparent;
    border-radius: 50%;
  }
  .ib[aria-expanded="true"] {
    color: var(--primary-strong);
    border-color: var(--primary);
  }
  .stored {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    margin: 0;
    padding: var(--gap-2) var(--gap-3);
    font-size: var(--fs-body);
    color: var(--amber);
    background: var(--amber-bg);
    border: 1px solid color-mix(in srgb, var(--amber) 45%, transparent);
    border-radius: var(--card-radius);
  }
  .none {
    display: grid;
    justify-items: center;
    gap: var(--gap-3);
    margin: 0;
    text-align: center;
    font-size: var(--fs-body);
  }
  .none p {
    margin: 0;
  }
  .muted {
    margin: 0;
    text-align: center;
    font-size: var(--fs-body);
    color: var(--text-muted);
  }
  .error {
    margin: 0;
    text-align: center;
    font-size: var(--fs-body);
    color: var(--red);
  }
  .skip {
    display: flex;
    align-items: center;
    gap: var(--gap-3);
    padding: var(--gap-2) var(--gap-3);
    font-size: var(--fs-body);
    color: var(--amber);
    background: var(--amber-bg);
    border: 1px solid color-mix(in srgb, var(--amber) 45%, transparent);
    border-radius: var(--card-radius);
  }
  .skip .grow {
    flex: 1;
    min-width: 0;
    color: var(--text);
  }
  .x-btn[aria-pressed="true"] {
    filter: brightness(1.1);
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: var(--gap-2);
  }
  .acts:not(.more) .x-chip,
  .skip .x-chip,
  .none .x-chip {
    min-height: var(--tap);
    font-size: var(--fs-body);
  }
  .more .x-chip {
    font-size: var(--fs-body);
    color: var(--text-2);
  }
  .x-chip[aria-pressed="true"] {
    color: var(--primary-strong);
    border-color: var(--primary);
    background: var(--gold-bg);
  }
  .x-chip:disabled {
    opacity: 0.45;
  }
  .details {
    display: grid;
    gap: var(--gap-2);
    margin: 0;
  }
  .details p {
    margin: 0;
  }
  .base {
    font-size: var(--fs-body);
  }
  .mods {
    margin: 0;
    padding: 0;
    list-style: none;
    display: grid;
    gap: 2px;
  }
  .mods li {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    padding: 3px 0;
    border-bottom: 1px solid var(--line-soft);
    color: var(--r-magic);
    font-size: var(--fs-body);
  }
  .mods li.implicit,
  .mods li.rune,
  .mods li.enchant {
    color: var(--text-2);
  }
  .mods li.off .t {
    color: var(--text-muted);
    text-decoration: line-through;
    text-decoration-color: var(--warn);
  }
  .tier {
    --c: var(--text-2);
    flex: none;
    display: grid;
    gap: 2px;
    justify-items: center;
    width: 40px;
  }
  .tier b {
    color: var(--c);
    font-family: var(--font-display);
    font-size: var(--fs-body);
    line-height: 1;
  }
  .tier i {
    display: flex;
    gap: 1px;
  }
  .tier u {
    width: 6px;
    height: 3px;
    background: var(--line);
  }
  .tier u.on {
    background: var(--c);
  }
  .t1 { --c: var(--r-rare); }
  .t2 { --c: var(--success); }
  .t3 { --c: var(--info); }
  .t4,
  .t5 { --c: var(--text-muted); }
  .tier.none b {
    color: var(--text-muted);
  }
</style>
