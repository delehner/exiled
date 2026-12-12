<script lang="ts">
  import Hint from "./Hint.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { track } from "./telemetry";
  import { i18n, t } from "./i18n/index.svelte";
  import Money from "./Money.svelte";
  import InfoTip from "./InfoTip.svelte";
  import LucideIcon from "./ui/LucideIcon.svelte";
  import { ageOf, modTemplate } from "./listingText";
  import { describeSearchError } from "./searchError";
  import type { ListingsPage } from "./types";

  // The listings a trade search returned, cheapest first, ten at a time. Used by the item
  // view and by Craft's "Buy vs craft", so both show the same list.
  //
  // Policy: nothing here searches by itself. "Load more" is one fetch of ten more listings
  // on the player's click, through the backend's rate limiter. "Copy whisper" puts the
  // listing's whisper text on the clipboard on the click (not restored: it is the
  // player's own copy) and "Open on trade site" opens the official trade page of this
  // exact search in the browser. An instant buyout listing (merchant tab) gets a tag and
  // "Go to hideout": the same trade page, where the player, logged in, clicks "Travel to
  // Hideout" himself. The overlay never handles the player's session cookie or any token,
  // so it cannot travel by itself (that needs GGG's OAuth API, planned after 1.0). exiled never opens the game's market and never types or
  // sends anything to the game: the player pastes the whisper in the game's chat.
  let {
    page = $bindable(),
    clickThrough,
    buy = false,
  }: {
    page: ListingsPage;
    clickThrough: boolean;
    /** The Buy view: the same list with the buy note open. */
    buy?: boolean;
  } = $props();

  let loading = $state(false);
  let error = $state<string | null>(null);
  let waitUntil = $state(0);
  let now = $state(Date.now());
  let copied = $state<string | null>(null);
  let copyTimer: ReturnType<typeof setTimeout> | undefined;

  const waitLeft = $derived(Math.max(0, Math.ceil((waitUntil - now) / 1000)));

  $effect(() => {
    if (waitUntil <= Date.now()) return;
    const timer = setInterval(() => {
      now = Date.now();
      if (now >= waitUntil) clearInterval(timer);
    }, 250);
    return () => clearInterval(timer);
  });

  /** Templates of the mods the search asked for, to highlight the same lines in each listing. */
  const wanted = $derived(
    new Set(
      (page.filters?.stats ?? [])
        .filter((s) => s.enabled && !s.id.startsWith("pseudo."))
        .map((s) => modTemplate(s.label)),
    ),
  );

  function fail(e: unknown) {
    const d = describeSearchError(e);
    if (d.waitSecs > 0) {
      now = Date.now();
      waitUntil = now + d.waitSecs * 1000;
    }
    error = d.text;
  }

  async function more() {
    if (loading || clickThrough || waitLeft > 0) return;
    loading = true;
    error = null;
    try {
      const next = await invoke<ListingsPage>("more_listings", { searchId: page.search_id });
      page = { ...next, filters: page.filters, skipped_mods: page.skipped_mods };
    } catch (e) {
      fail(e);
    } finally {
      loading = false;
    }
  }

  async function copyWhisper(id: string) {
    if (clickThrough) return;
    error = null;
    try {
      await invoke("copy_whisper", { searchId: page.search_id, listingId: id });
      track({ type: "hub_action", action: "buy_copy_whisper" });
      copied = id;
      clearTimeout(copyTimer);
      copyTimer = setTimeout(() => (copied = null), 3000);
    } catch (e) {
      fail(e);
    }
  }

  async function openSite() {
    if (clickThrough) return;
    error = null;
    try {
      await invoke("open_trade_page", { searchId: page.search_id });
      track({ type: "hub_action", action: "open_trade" });
    } catch (e) {
      fail(e);
    }
  }

  const age = (iso: string | null) => ageOf(iso, i18n.locale);

  type Mod = ListingsPage["listings"][number]["mods"][number];
  /** A line the search asked for (highlighted). */
  const isHit = (m: Mod) =>
    (m.kind === "explicit" || m.kind === "fractured" || m.kind === "crafted") && wanted.has(modTemplate(m.text));
  /** Mods shown before "+N more": the lines the search asked for, else the first ones, up to two, in their order. */
  const SHOWN_MODS = 2;
  function shownMods(all: Mod[], expanded: boolean): { shown: Mod[]; hidden: number } {
    if (expanded || all.length <= SHOWN_MODS) return { shown: all, hidden: 0 };
    const keep = new Set<number>();
    all.forEach((m, i) => {
      if (keep.size < SHOWN_MODS && isHit(m)) keep.add(i);
    });
    for (let i = 0; i < all.length && keep.size < SHOWN_MODS; i++) keep.add(i);
    return { shown: all.filter((_, i) => keep.has(i)), hidden: all.length - keep.size };
  }
  /** Listings whose every mod is shown. */
  let open = $state(new Set<string>());
  function toggleMods(id: string) {
    const next = new Set(open);
    if (!next.delete(id)) next.add(id);
    open = next;
  }
</script>

<section class="listings" aria-label={t("hub.listings.title")}>
  <header>
    <h3 class="x-cap">{buy ? t("hub.buy.title") : t("hub.listings.title")}</h3>
    <span class="count" role="status">{t("hub.listings.shown", { shown: page.listings.length, total: page.total })}</span>
    <button type="button" class="x-chip" disabled={clickThrough} onclick={() => openSite()}><LucideIcon name="external-link" size={18} />{t("hub.openSite")}</button>
  </header>

  {#if buy}
    <Hint tip={t("hub.buy.note")} />
  {/if}

  {#if page.listings.length === 0}
    <p class="note" role="status"><LucideIcon name="info" size={18} />{t("hub.listings.noPrices")}</p>
  {/if}

  <ol>
    {#each page.listings as l (l.id)}
      {@const mods = shownMods(l.mods, open.has(l.id))}
      <li>
        <div class="top">
          <span class="price"><Money amount={l.amount} unit={l.currency_name ?? l.currency} /></span>
          <span class="acts">
            {#if l.instant_buyout}
              <button
                type="button"
                class="x-chip act"
                title={t("hub.hideout.tip")}
                disabled={clickThrough}
                data-testid="go-hideout"
                onclick={() => openSite()}><LucideIcon name="door-open" size={18} />{t("hub.hideout.go")}</button
              >
              {#if l.can_whisper}
                <button
                  type="button"
                  class="icon"
                  disabled={clickThrough}
                  aria-label={copied === l.id ? t("hub.whisper.copied") : t("hub.whisper.copy")}
                  title={copied === l.id ? t("hub.whisper.copied") : t("hub.whisper.copy")}
                  onclick={() => copyWhisper(l.id)}><LucideIcon name={copied === l.id ? "check" : "copy"} size={18} /></button
                >
              {/if}
            {:else}
              <button
                type="button"
                class="x-chip act"
                class:done={copied === l.id}
                disabled={clickThrough || !l.can_whisper}
                onclick={() => copyWhisper(l.id)}
                title={l.can_whisper ? "" : t("hub.whisper.none")}
                ><LucideIcon name={copied === l.id ? "check" : "copy"} size={18} />{copied === l.id ? t("hub.whisper.copied") : t("hub.whisper.copy")}</button
              >
            {/if}
          </span>
        </div>
        <div class="meta">
          <span class="badges">
            {#if l.seller_status}
              <span class="x-badge {l.seller_status === 'online' ? 'good' : 'amber'}"
                ><LucideIcon name={l.seller_status === "online" ? "signal" : "clock"} size={16} />{t(l.seller_status === "online" ? "hub.seller.online" : "hub.seller.afk")}</span
              >
            {/if}
            {#if l.instant_buyout}
              <span class="x-badge gold" title={t("hub.instant.tip")}><LucideIcon name="zap" size={16} />{t("hub.instant.tag")}</span>
            {/if}
          </span>
          {#if age(l.indexed)}<span class="age">{t("hub.listings.listed", { age: age(l.indexed) ?? "" })}</span>{/if}
        </div>
        {#if l.mods.length}
          <ul class="mods" id="mods-{l.id}">
            {#each mods.shown as m, i (i)}
              {@const hit = isHit(m)}
              <li class={m.kind} class:hit>
                {#if hit}<LucideIcon name="check" size={14} stroke={3} />{/if}<span>{m.text}</span>
              </li>
            {/each}
          </ul>
        {/if}
        {#if mods.hidden > 0 || open.has(l.id)}
            <button type="button" class="more" aria-controls="mods-{l.id}" aria-expanded={open.has(l.id)} onclick={() => toggleMods(l.id)}
              >{open.has(l.id) ? t("trade.listings.fewerMods") : t("trade.listings.moreMods", { count: mods.hidden })}<LucideIcon
                name="chevron-down"
                size={16}
              /></button
            >
        {/if}
      </li>
    {/each}
  </ol>

  {#if error}<p class="error" role="alert"><LucideIcon name="triangle-alert" size={18} />{error}</p>{/if}

  <footer>
    {#if page.has_more}
      <button type="button" class="x-chip" disabled={clickThrough || loading || waitLeft > 0} onclick={more}>
        <LucideIcon name="chevron-down" size={18} />{loading ? "…" : waitLeft > 0 ? t("hub.wait", { seconds: waitLeft }) : t("hub.listings.more")}
      </button>
    {/if}
    <InfoTip label={t("hub.listings.why")}><p>{t("hub.listings.explain")}</p></InfoTip>
  </footer>
</section>

<style>
  .listings {
    display: grid;
    gap: var(--gap-2);
    min-width: 0;
  }
  header {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    flex-wrap: wrap;
  }
  h3 {
    margin: 0;
    padding: 0;
    font-weight: 400;
    background: none;
  }
  .count {
    flex: 1;
    font-size: var(--fs-secondary);
    color: var(--text-muted);
  }
  header .x-chip,
  footer .x-chip {
    min-height: var(--tap);
  }
  .note,
  .error {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    margin: 0;
    font-size: var(--fs-body);
    color: var(--text-2);
  }
  .error {
    color: var(--red);
  }
  ol {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: var(--gap-2);
  }
  /* One listing, the look of the Recentes rows (B.4): a framed card, the price big on the left. */
  ol > li {
    display: grid;
    gap: var(--gap-1);
    min-width: 0;
    padding: var(--gap-2) var(--gap-3) var(--gap-2) var(--screen-pad);
    background: linear-gradient(180deg, var(--surface-2), var(--surface));
    border: 1px solid var(--line-strong);
    border-left: 4px solid var(--r-currency, var(--primary));
    border-radius: var(--card-radius);
  }
  .top {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    flex-wrap: wrap;
    min-height: var(--tap);
  }
  .price {
    font-family: var(--font-display);
    font-size: var(--fs-num-sm);
    font-weight: 700;
    line-height: 1;
    color: var(--primary-strong);
  }
  .badges {
    display: inline-flex;
    flex-wrap: wrap;
    gap: var(--gap-1);
  }
  .acts {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: var(--gap-1);
  }
  .act {
    min-height: var(--tap);
  }
  .act.done {
    color: var(--good);
    border-color: var(--good);
  }
  .icon {
    display: inline-grid;
    place-items: center;
    width: var(--tap);
    height: var(--tap);
    padding: 0;
    color: var(--text-2);
    background: none;
    border-color: transparent;
  }
  .mods {
    list-style: none;
    margin: 0;
    padding: 0;
    font-size: var(--fs-secondary);
    color: var(--text-2);
  }
  .mods li {
    display: flex;
    align-items: baseline;
    gap: 4px;
    padding: 1px 0;
    overflow-wrap: anywhere;
  }
  .mods li :global(.lucide) {
    align-self: center;
    color: var(--good);
  }
  .mods li.hit {
    color: var(--r-magic);
    font-weight: 600;
  }
  .mods li.implicit,
  .mods li.enchant,
  .mods li.rune {
    color: var(--text-muted);
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-2);
  }
  .age {
    font-size: var(--fs-secondary);
    color: var(--text-muted);
  }
  .more {
    justify-self: start;
    display: inline-flex;
    align-items: center;
    gap: 4px;
    margin-left: -8px;
    min-height: 32px;
    padding: 0 8px;
    font-family: var(--font-ui);
    font-size: var(--fs-secondary);
    font-weight: 400;
    letter-spacing: 0;
    color: var(--text-2);
    background: none;
    border-color: transparent;
  }
  .more[aria-expanded="true"] :global(.lucide) {
    transform: rotate(180deg);
  }
  footer {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
  }
</style>
