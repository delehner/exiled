<script lang="ts">
  import Hint from "./Hint.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { track } from "./telemetry";
  import { i18n, t } from "./i18n/index.svelte";
  import Money from "./Money.svelte";
  import InfoTip from "./InfoTip.svelte";
  import IconAction from "./ui/IconAction.svelte";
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
</script>

<section class="listings" aria-label={t("hub.listings.title")}>
  <header>
    <h3>{buy ? t("hub.buy.title") : t("hub.listings.title")}</h3>
    <span class="count" role="status">{t("hub.listings.shown", { shown: page.listings.length, total: page.total })}</span>
    <button class="link" disabled={clickThrough} onclick={() => openSite()}>{t("hub.openSite")}</button>
  </header>

  {#if buy}
    <Hint tip={t("hub.buy.note")} />
  {/if}

  {#if page.listings.length === 0}
    <p class="note" role="status">{t("hub.listings.noPrices")}</p>
  {/if}

  <ol>
    {#each page.listings as l (l.id)}
      <li>
        <div class="top">
          <span class="price"><Money amount={l.amount} unit={l.currency_name ?? l.currency} /></span>
          {#if l.seller_status}
            <span class="chip {l.seller_status}">{t(l.seller_status === "online" ? "hub.seller.online" : "hub.seller.afk")}</span>
          {/if}
          {#if age(l.indexed)}<span class="age">{t("hub.listings.listed", { age: age(l.indexed) ?? "" })}</span>{/if}
          {#if l.instant_buyout}
            <span class="chip instant" title={t("hub.instant.tip")}>{t("hub.instant.tag")}</span>
          {/if}
          <span class="acts">
            {#if l.instant_buyout}
              <IconAction
                icon="portal"
                tone="accent"
                label={t("hub.hideout.go")}
                tip={t("hub.hideout.tip")}
                disabled={clickThrough}
                data-testid="go-hideout"
                onclick={() => openSite()}
              />
            {/if}
            {#if l.can_whisper || !l.instant_buyout}
              <button
                class="whisper"
                disabled={clickThrough || !l.can_whisper}
                onclick={() => copyWhisper(l.id)}
                title={l.can_whisper ? "" : t("hub.whisper.none")}
                >{copied === l.id ? t("hub.whisper.copied") : t("hub.whisper.copy")}</button
              >
            {/if}
          </span>
        </div>
        {#if l.mods.length}
          <ul class="mods">
            {#each l.mods as m, i (i)}
              <li class={m.kind} class:hit={m.kind === "explicit" || m.kind === "fractured" || m.kind === "crafted" ? wanted.has(modTemplate(m.text)) : false}>
                {m.text}
              </li>
            {/each}
          </ul>
        {/if}
      </li>
    {/each}
  </ol>

  {#if error}<p class="error" role="alert">{error}</p>{/if}

  <footer>
    {#if page.has_more}
      <button class="text" disabled={clickThrough || loading || waitLeft > 0} onclick={more}>
        {loading ? "…" : waitLeft > 0 ? t("hub.wait", { seconds: waitLeft }) : t("hub.listings.more")}
      </button>
    {/if}
    <InfoTip label={t("hub.listings.why")}><p>{t("hub.listings.explain")}</p></InfoTip>
  </footer>
</section>

<style>
  .listings {
    display: grid;
    gap: var(--space-2);
  }
  header {
    display: flex;
    align-items: baseline;
    gap: var(--space-2);
    flex-wrap: wrap;
  }
  h3 {
    margin: 0;
    font-size: var(--fs-md);
  }
  .count {
    flex: 1;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .note {
    margin: 0;
    padding: var(--space-2) var(--space-3);
    font-size: var(--fs-xs);
    color: var(--text-2);
    background: var(--surface-sunken);
    border-left: 3px solid var(--info);
  }
  ol {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: var(--space-2);
  }
  ol > li {
    padding: var(--space-2) var(--space-3);
    background: var(--surface-sunken);
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
  }
  .top {
    display: flex;
    align-items: center;
    gap: var(--space-2);
    flex-wrap: wrap;
  }
  .price {
    font-family: var(--font-display);
    font-size: var(--fs-lg);
    font-weight: 700;
    color: var(--r-currency, var(--text));
  }
  .age {
    flex: 1;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .chip {
    padding: 0 6px;
    border: 1px solid var(--chip-line);
    border-radius: var(--ui-radius-tag);
    font-size: var(--fs-2xs);
  }
  .chip.online {
    color: var(--success);
    border-color: var(--success);
  }
  .chip.afk {
    color: var(--caution);
    border-color: var(--caution);
  }
  .acts {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: var(--space-1);
  }
  .chip.instant {
    color: var(--primary-strong);
    border-color: var(--primary);
  }
  .whisper {
    min-height: 32px;
    font-size: var(--fs-xs);
  }
  .mods {
    list-style: none;
    margin: var(--space-1) 0 0;
    padding: 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .mods li {
    padding: 1px 0;
  }
  .mods li.hit {
    color: var(--r-magic);
    font-weight: 600;
  }
  .mods li.hit::before {
    content: "✓ ";
    color: var(--success);
  }
  .mods li.implicit,
  .mods li.enchant,
  .mods li.rune {
    color: var(--text-faint);
  }
  .error {
    margin: 0;
    font-size: var(--fs-sm);
    color: var(--danger);
  }
  footer {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
</style>
