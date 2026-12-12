<script lang="ts">
  import Hint from "./Hint.svelte";
  import { t } from "./i18n/index.svelte";
  import { reasonText } from "./i18n/errors";
  import { GAME_LANGUAGE_NAMES, slotName } from "./i18n/names";
  import { navigate } from "./nav.svelte";
  import { hub, checkPrice, loadDefaultSearch, loadListings, searchedAgain } from "./itemHubStore.svelte";
  import { isEdited, shownQuote } from "./searchResult";
  import { invoke } from "@tauri-apps/api/core";
  import type { CheckEvent, HubAction, Item, ItemKind, KindInfo, Quote, Rarity, Settings } from "./types";
  import Chip from "./ui/Chip.svelte";
  import IconAction from "./ui/IconAction.svelte";
  import KindActions from "./KindActions.svelte";
  import GameIcon from "./GameIcon.svelte";
  import Icon from "./Icon.svelte";
  import PriceHero from "./PriceHero.svelte";
  import PricePin from "./PricePin.svelte";
  import Money from "./Money.svelte";
  import BuildChip from "./BuildChip.svelte";
  import ListingsList from "./ListingsList.svelte";
  import TradeFilterEditor from "./TradeFilterEditor.svelte";
  import WealthStack from "./WealthStack.svelte";
  import { gear } from "./gear.svelte";

  // The item view: what the price-check hotkey copied, and what to do with it. The hotkey
  // only selects the item; each action below is a click (or, when the player turned it on in
  // the settings, runs with the press). Buying never touches the game: "Copy whisper" and
  // "Open on trade site" are the only buy actions, and the player pastes the whisper in
  // the game's chat.
  let {
    check,
    settings,
    clickThrough,
    compareSlots,
    onsettings,
    onopensettings,
    askPrompt,
  }: {
    check: Extract<CheckEvent, { item: Item }>;
    settings: Settings;
    clickThrough: boolean;
    /** Slots of the build the item can be compared to. */
    compareSlots: string[];
    onsettings: (s: Settings) => void;
    onopensettings: () => void;
    askPrompt: string;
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
  const hasBar = $derived(!!info?.actions.some((a) => ["filters", "price", "listings", "craft", "buy"].includes(a)));
  const can = (a: HubAction) => info?.actions.includes(a) ?? false;
  const KIND_KEY: Record<ItemKind, `kind.${string}`> = {
    gear: "kind.gear", flask: "kind.flask", charm: "kind.charm", jewel: "kind.jewel", currency: "kind.currency",
    omen: "kind.omen", rune: "kind.rune", soul_core: "kind.soulCore", skill_gem: "kind.skillGem", support_gem: "kind.supportGem",
    waystone: "kind.waystone", tablet: "kind.tablet", relic: "kind.relic", key: "kind.key", logbook: "kind.logbook",
    quest: "kind.quest", unknown: "kind.unknown",
  };
  // One result at a time: the last search that found nothing hides any earlier price, so
  // the price, its confidence and the listings never come from different searches.
  const empty = $derived(hub.error === "no_listings");
  const quote = $derived<Quote | null>(shownQuote(hub, check.status === "priced" ? check.quote : null));
  const search = $derived(
    hub.defaultSearch ??
      (check.status === "priced" ? check.quote.filters && { filters: check.quote.filters, skipped_mods: check.quote.skipped_mods } : null) ??
      (check.status === "no_price" ? check.search : null),
  );
  const skipped = $derived(hub.edited ? [] : (search?.skipped_mods ?? []));
  const tradable = $derived(TRADED.includes(item.rarity));
  const craftable = $derived(CRAFTABLE.includes(item.rarity));
  const lookingUp = $derived(hub.pricing && check.status === "parsed");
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

  /** Listing prices in the quote's unit, for the dots of the strip (only when they share it). */
  const points = $derived.by(() => {
    if (!quote || !hub.page) return [];
    const same = hub.page.listings.every((l) => (l.currency_name ?? l.currency) === quote.unit);
    return same ? hub.page.listings.map((l) => l.amount) : [];
  });

  const canAct = $derived(!clickThrough && waiting === 0);

  function toggleFilters() {
    if (hub.panel === "filters") {
      hub.panel = "none";
      return;
    }
    hub.panel = "filters";
    if (!search) loadDefaultSearch();
  }

  function showListings(panel: "listings" | "buy") {
    if (hub.panel === panel && hub.page) {
      hub.panel = "none";
      return;
    }
    if (hub.page) hub.panel = panel;
    else loadListings(panel);
  }

  const TIER_COLOR = ["", "t1", "t2", "t3", "t4", "t5"];
  const tierClass = (n: number) => TIER_COLOR[Math.min(Math.max(n, 1), 5)];
  const isSkipped = (text: string) => skipped.some((s) => s === text || s.includes(text));
</script>

<section class="result {item.rarity}" aria-label={t("app.price.section")}>
  <header class="item">
    {#if quote?.icon}<GameIcon url={quote.icon} alt={t("icon.item")} size="40px" />{/if}
    <h2 class="name">{item.name ?? item.base_type}</h2>
    {#if info}<p class="kindchip"><Chip tone="neutral" glyph={info.kind === "unknown" ? "?" : "◆"}>{t(KIND_KEY[info.kind] as never)}</Chip></p>{/if}
    {#if gear.press}<p class="kindchip" data-testid="gear-saved"><Chip tone={gear.press.status === "saved" ? "ok" : "warn"} glyph={gear.press.status === "saved" ? "✓" : "!"} caps={false}>{gear.press.status === "saved" ? t("hub.gearSaved", { slot: slotName(gear.press.slot) }) : t("hub.gearNoCharacter")}</Chip></p>{/if}
    <p class="meta">
      {#if item.name}<span>{item.base_type}</span>{/if}
      {#if item.item_class}<span>{item.item_class}</span>{/if}
      {#if item.item_level}<span>{t("app.item.ilvl", { level: item.item_level })}</span>{/if}
      {#if item.stack_size}<span>{t("app.item.stack", { current: item.stack_size.current, max: item.stack_size.max })}</span>{/if}
      {#if item.corrupted}<span class="corrupted">{t("app.item.corrupted")}</span>{/if}
      {#if item.language && item.language !== "en"}<span title={t("app.item.languageHint")}>{t("app.item.language", { language: GAME_LANGUAGE_NAMES[item.language] })}</span>{/if}
    </p>
  </header>

  {#if lookingUp}
    <p class="muted" role="status">{t("app.price.lookingUp")}</p>
  {:else if quote}
    <PriceHero {quote} {points} edited={isEdited(hub)} stack={item.stack_size?.current ?? 1} stackable={!!item.stack_size}>
      {#snippet extra()}{#if item.rarity === "currency" && quote.source !== "trade"}<PricePin name={item.base_type} {quote} />{/if}{/snippet}
    </PriceHero>
  {:else if empty}
    <div class="empty" role="status">
      <p class="muted">{t("quote.noListings")}</p>
      {#if hub.panel !== "filters" && can("filters")}<button class="link" disabled={!tradable} onclick={toggleFilters}>{t("quote.relax")}</button>{/if}
    </div>
  {:else if check.status === "no_price" && check.reason === "trade_disabled"}
    <Hint tip={t("app.price.tradeOff")} />
    <button class="link" onclick={onopensettings}>{t("app.openSettings")}</button>
  {:else if check.status === "no_price"}
    <div class="empty">
      <p class="muted">{reasonText(check.reason, check.code)}</p>
      {#if check.code?.code === "no_listings" && search && hub.panel !== "filters" && can("filters")}<button class="link" disabled={!tradable} onclick={toggleFilters}>{t("quote.relax")}</button>{/if}
    </div>
  {:else}
    <Hint tip={t("hub.selected")} />
  {/if}

  {#if basePrice}
    <p class="base">
      <Chip tone="neutral">{t("quote.uniqueBase")}: <Money amount={basePrice.value} unit={basePrice.unit} /></Chip>
      <Hint tip={t("quote.uniqueBaseTip")} />
    </p>
  {/if}

  {#if hub.error && !empty}
    <p class="error" role="alert">{hub.error}</p>
  {/if}
  {#if waiting > 0}<p class="muted" role="status">{t("trade.rateLimit", { seconds: waiting })}</p>{/if}

  <BuildChip {check} />

  {#if skipped.length}
    <details class="chip warn">
      <summary>
        <span class="arrow" aria-hidden="true">i</span>
        <strong>{t("hub.skipped", { count: skipped.length })}</strong>
      </summary>
      <p>{t("hub.skipped.why", { mods: skipped.join("; ") })}</p>
    </details>
  {/if}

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

  {#if hasBar}
  <nav class="acts" aria-label={t("app.itemActions")}>
    {#if can("filters")}<button class="act ico" disabled={!tradable} aria-pressed={hub.panel === "filters"} onclick={toggleFilters} aria-label={t("hub.act.filters")} title={t("hub.act.filters")}
      ><Icon name="filters" size={18} /></button
    >{/if}
    {#if can("price")}<button class="act ico" disabled={!canAct || hub.pricing} aria-busy={hub.pricing} onclick={checkPrice} aria-label={t("hub.act.price")} title={t("hub.act.price")}
      ><Icon name="price" size={18} /></button
    >{/if}
    {#if can("listings")}<button class="act ico" disabled={!canAct || !tradable} aria-pressed={hub.panel === "listings"} onclick={() => showListings("listings")} aria-label={t("hub.act.listings")} title={t("hub.act.listings")}
      ><Icon name="listings" size={18} /></button
    >{/if}
    {#if can("craft")}<button
      class="act ico"
      disabled={!craftable}
      aria-label={t("hub.act.craft")}
      title={t("hub.act.craft")}
      onclick={() => navigate({ view: "craft", target: { kind: "last_checked" } })}
      ><Icon name="craft" size={18} /></button
    >{/if}
    {#if can("buy")}<button class="act ico" disabled={!canAct || !tradable} aria-pressed={hub.panel === "buy"} onclick={() => showListings("buy")} aria-label={t("hub.act.buy")} title={t("hub.act.buy")}
      ><Icon name="buy" size={18} /></button
    >{/if}
    <Hint name={t("hub.acts.note")}><p>{t("hub.acts.note")}</p><p>{t("hub.acts.explain")}</p></Hint>
  </nav>
  {/if}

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
</section>

<nav class="links" aria-label={t("hub.more")}>
  {#if compareSlots.length === 1}
    <IconAction icon="compare" label={t("app.compareTo", { slot: slotName(compareSlots[0]) })} onclick={() => navigate({ view: "upgrades", slot: compareSlots[0], compare: { kind: "last_checked" } })} />
  {:else if compareSlots.length}
    <span class="muted">{t("app.compareToMy")}</span>
    {#each compareSlots as slot (slot)}
      <button class="link" onclick={() => navigate({ view: "upgrades", slot, compare: { kind: "last_checked" } })}>{slotName(slot)}</button>
    {/each}
  {/if}
  <!-- Pre-fills the question; the assistant runs only when the player clicks Send. -->
  <IconAction icon="agent" label={t("app.askAssistant")} onclick={() => navigate({ view: "agent", prompt: askPrompt })} />
</nav>

<style>
  /* Framed like the site's panels (item-tooltip frame). */
  .result {
    position: relative;
    display: grid;
    gap: var(--space-3);
    margin: 0 0 var(--space-3);
    padding: var(--space-3);
    background: linear-gradient(180deg, var(--surface-2), var(--surface));
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    box-shadow: var(--frame);
  }
  .result::before {
    content: "";
    position: absolute;
    inset: -1px;
    pointer-events: none;
    --c: var(--rarity, var(--primary));
    background: linear-gradient(var(--c), var(--c)) top left / 12px 1px no-repeat,
      linear-gradient(var(--c), var(--c)) top left / 1px 12px no-repeat,
      linear-gradient(var(--c), var(--c)) top right / 12px 1px no-repeat,
      linear-gradient(var(--c), var(--c)) top right / 1px 12px no-repeat,
      linear-gradient(var(--c), var(--c)) bottom left / 12px 1px no-repeat,
      linear-gradient(var(--c), var(--c)) bottom left / 1px 12px no-repeat,
      linear-gradient(var(--c), var(--c)) bottom right / 12px 1px no-repeat,
      linear-gradient(var(--c), var(--c)) bottom right / 1px 12px no-repeat;
  }
  .result.rare { --rarity: var(--r-rare); }
  .result.unique { --rarity: var(--r-unique); }
  .result.magic { --rarity: var(--r-magic); }
  .result.currency { --rarity: var(--r-currency); }
  .item {
    display: grid;
    justify-items: center;
    padding-bottom: var(--space-2);
    text-align: center;
    background: linear-gradient(90deg, transparent, var(--line-strong), transparent) bottom / 100% 1px no-repeat;
  }
  .item .name {
    margin: 0;
    padding: 0;
    font-size: var(--fs-xl);
    letter-spacing: 0.05em;
    color: var(--rarity, var(--text));
    background: none;
  }
  .base {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    justify-content: center;
    margin: 0;
  }
  .kindchip {
    margin: 2px 0;
  }
  .empty {
    display: grid;
    justify-items: center;
    gap: var(--space-1);
    text-align: center;
  }
  .empty p {
    margin: 0;
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 0 var(--space-2);
    margin: 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .meta span + span::before {
    content: "·";
    margin-right: var(--space-2);
  }
  .corrupted {
    color: var(--danger);
  }
  .muted {
    margin: 0;
    text-align: center;
    font-size: var(--fs-sm);
    color: var(--text-muted);
  }
  .error {
    margin: 0;
    text-align: center;
    font-size: var(--fs-sm);
    color: var(--danger);
  }
  .chip {
    --c: var(--warn);
    border: 1px solid var(--c);
    border-radius: var(--radius);
    background: color-mix(in srgb, var(--c) 12%, var(--surface-sunken));
    font-size: var(--fs-sm);
  }
  .chip summary {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    min-height: 40px;
    padding: 4px var(--space-3);
    cursor: pointer;
    list-style: none;
  }
  .chip summary::-webkit-details-marker {
    display: none;
  }
  .chip summary:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 1px;
  }
  .chip .arrow {
    display: inline-grid;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    border: 1px solid var(--c);
    color: var(--c);
    font-weight: 700;
    font-size: var(--fs-xs);
  }
  .chip strong {
    color: var(--c);
  }
  .chip p {
    margin: 0;
    padding: 0 var(--space-3) var(--space-2);
    color: var(--text-2);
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
    font-size: var(--fs-sm);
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
    font-size: var(--fs-sm);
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
  .acts {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: var(--space-2);
  }
  /* Icons only, all the same size and evenly spaced; the name is the aria-label and the
     title tooltip, and the global :focus-visible ring shows keyboard focus. */
  .act.ico {
    width: 2.25rem;
    min-height: 2.25rem;
    padding: 0;
  }
  .act[aria-busy="true"] {
    opacity: 0.6;
  }
  .act[aria-pressed="true"] {
    color: var(--primary-strong);
    border-color: var(--primary);
  }
  .links {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    margin: 0 0 var(--space-3);
  }
</style>
