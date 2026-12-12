<script lang="ts">
  // Guia › Campanha (change overlay-ia-personagem-hub, chunk C; replaces CampaignStep): act rings
  // with "N feitas", the "Você está aqui" card with whole-row checkboxes, the next three zones in
  // a vertical stepper, the later and the done zones collapsed, and the one primary button "Zona
  // concluída". Marks are the player's clicks or live log lines only, per confirmed character
  // (change `guide-window`): without one, the state shows and nothing can be checked. The tab
  // and the in-game guide window share Rust's marks (`active-guide` event), both ways.
  import { invoke } from "@tauri-apps/api/core";
  import { t } from "../i18n/index.svelte";
  import { actName, HIGHLIGHT_KEYS, highlightText, promptLines, taskText, type GuideState, type HighlightView, type ZoneView } from "../activeGuide";
  import LucideIcon from "../ui/LucideIcon.svelte";
  import { offerUndo } from "../undo.svelte";
  import { openPicker } from "../pickerState.svelte";
  import { navigate } from "../nav.svelte";
  import { gear } from "../gear.svelte";
  import { bindToCharacter, characterKey } from "./undoBinding";
  import { actRings, currentIndex, doneCount, doneZones, HIGHLIGHT_ICON, laterZones, nextZones } from "./campaign";

  let { guide }: { guide: GuideState | null } = $props();

  const campaign = $derived(guide?.campaign ?? null);
  const zones = $derived(campaign?.zones ?? []);
  const current = $derived(zones[currentIndex(zones)] ?? null);
  const place = $derived(campaign?.place ?? null);
  const canMark = $derived(campaign?.character_known ?? false);
  const rings = $derived(actRings(campaign?.act ?? null, zones));
  const done = $derived(doneZones(zones));
  const next = $derived(nextZones(zones));
  const later = $derived(laterZones(zones));
  const open = $derived(campaign?.open ?? []);

  let showDone = $state(false);
  let showLater = $state(false);
  let openZone = $state<string | null>(null);

  const warn = (what: string) => (e: unknown) => console.warn(`could not ${what}`, e);
  const tick = (id: string, on: boolean) => invoke("active_guide_tick", { id, done: on }).catch(warn("tick it"));
  const markZone = (area: string, on: boolean) => invoke("active_guide_mark_zone", { area, done: on }).catch(warn("mark the zone"));
  const showInGame = () => invoke("active_guide_show").catch(warn("show the zone guide"));
  const promptDone = (key: string) => invoke("active_guide_done", { key }).catch(warn("mark it done"));
  const dismiss = (key: string) => invoke("active_guide_dismiss", { key }).catch(warn("dismiss it"));

  /** A checkbox shows what Rust keeps, not the click: it goes back until the `active-guide`
   * event sets it, so a refused click never leaves it toggled. */
  function settle(e: Event): boolean {
    const box = e.currentTarget as HTMLInputElement;
    const wanted = box.checked;
    box.checked = !wanted;
    return wanted;
  }

  /** "Zona concluída": ticks the zone the player is in, with "Desfazer" bound to this
   * character (after a switch it does nothing: Rust's commands act on the active one). */
  function finishZone(zone: ZoneView) {
    markZone(zone.area, true);
    const owner = characterKey(gear.info);
    // No known profile yet (first get_gear pending): no "Desfazer" that could do nothing.
    if (owner === null) return;
    const undo = bindToCharacter(owner, () => gear.info, async () => {
      await markZone(zone.area, false);
    });
    offerUndo(
      t("guide.zoneDone"),
      async () => {
        await undo();
      },
      { icon: "circle-check" },
    );
  }

  const C = 2 * Math.PI * 22;
</script>

{#snippet zoneRow(zone: ZoneView, tone: "next" | "later" | "done")}
  <li class="zone {tone}" class:side={zone.side}>
    <label class="zline">
      <input
        class="dot"
        type="checkbox"
        checked={zone.checked}
        disabled={!canMark}
        aria-label={t("guide.campaign.markZone", { area: zone.area })}
        onchange={(e) => markZone(zone.area, settle(e))}
      />
      <span class="zname">{zone.area}</span>
      {#if zone.side}<span class="x-badge amber">{t("guide.campaign.side")}</span>{:else if zone.waypoint}<span class="x-badge" title={t("guide.campaign.waypoint")}>WP</span>{/if}
    </label>
    {#if zone.highlights.length > 0 || zone.tasks.length > 0}
      <button
        type="button"
        class="todos"
        aria-expanded={openZone === zone.area}
        aria-label={zone.highlights.length > 0 ? t("guide.campaign.todos", { left: zone.highlights.filter((h) => !h.done).length, count: zone.highlights.length }) : zone.area}
        onclick={() => (openZone = openZone === zone.area ? null : zone.area)}
      >
        {#if zone.highlights.length > 0}{zone.highlights.filter((h) => !h.done).length}{/if}<LucideIcon name={openZone === zone.area ? "chevron-down" : "chevron-right"} size={18} />
      </button>
    {/if}
    {#if openZone === zone.area}
      <ul class="checks sub">
        {#each zone.tasks as item, i (i)}
          <li class="info" class:done={item.done}><span class="kind"><LucideIcon name="flag" size={20} /></span><span class="ctext">{taskText(item.task)}</span></li>
        {/each}
        {#each zone.highlights as h (h.id)}{@render check(h)}{/each}
      </ul>
    {/if}
  </li>
{/snippet}

{#snippet check(h: HighlightView)}
  <li class:done={h.done}>
    <label class="cline">
      <input class="box" type="checkbox" checked={h.done} disabled={!canMark} onchange={(e) => tick(h.id, settle(e))} />
      <span class="kind {h.kind}" title={t(HIGHLIGHT_KEYS[h.kind])}><LucideIcon name={HIGHLIGHT_ICON[h.kind]} size={22} /></span>
      <span class="sr">{t(HIGHLIGHT_KEYS[h.kind])}:</span>
      <span class="ctext">{highlightText(h)}</span>
    </label>
  </li>
{/snippet}

{#if !guide?.active}
  <div class="empty" data-testid="guide-off">
    <LucideIcon name="map" size={32} />
    <p>{t("guide.off")}</p>
    <button type="button" class="x-chip tap" onclick={() => navigate({ view: "settings", section: "ingame" })}>
      <LucideIcon name="settings" size={18} />{t("shell.tab.settings")}
    </button>
  </div>
{:else}
  {#if !canMark}
    <!-- No confirmed character: the state shows, nothing can be checked (change `guide-window`). -->
    <p class="who" role="status">
      <span>{t("guide.campaign.whoChecks")}</span>
      <button type="button" class="x-chip tap" onclick={openPicker}><LucideIcon name="user-round" size={18} />{t("app.char.which")}</button>
    </p>
  {/if}

  <div class="rings" role="group" aria-label={t("guide.view.campaign")}>
    {#each rings as r (r.act)}
      <div class="ring" class:on={r.current} aria-current={r.current ? "step" : undefined}>
        <svg viewBox="0 0 54 54" aria-hidden="true">
          <circle cx="27" cy="27" r="22" class="track" />
          {#if r.fraction > 0}
            <circle cx="27" cy="27" r="22" class="arc" stroke-dasharray="{r.fraction * C} {C}" transform="rotate(-90 27 27)" />
          {/if}
          <text x="50%" y="54%" dominant-baseline="middle" text-anchor="middle">{r.act}</text>
        </svg>
        <span class="x-sec">{actName(r.act)}</span>
      </div>
    {/each}
    <button type="button" class="ring donebtn" aria-expanded={showDone} disabled={done.length === 0} onclick={() => (showDone = !showDone)}>
      <span class="donebadge"><LucideIcon name="check" size={20} />{doneCount(zones)}</span>
      <span class="x-sec">{t("guide.doneLabel")}</span>
    </button>
  </div>

  {#if showDone && done.length > 0}
    <ul class="zones donelist">
      {#each done as zone (zone.area)}{@render zoneRow(zone, "done")}{/each}
    </ul>
  {/if}

  {#if place || zones.length > 0}
    <div class="stepper">
      <span class="rail" aria-hidden="true"></span>
      {#if place}
        <section class="here" aria-labelledby="here-title">
          <span class="node" aria-hidden="true"></span>
          <div class="x-between">
            <h3 id="here-title" class="area" title={t("guide.campaign.here")}>{place.area}</h3>
            <button type="button" class="icon" onclick={showInGame} aria-label={t("activeGuide.showInGame")} title={t("activeGuide.showInGame")}>
              <LucideIcon name="eye" size={22} />
            </button>
          </div>
          {#if place.highlights.length > 0 || (campaign?.passives_pending ?? 0) > 0 || campaign?.trial}
            <ul class="x-card checks" aria-label={t("guide.campaign.here")}>
              {#each place.highlights as h (h.id)}{@render check(h)}{/each}
              {#if campaign?.trial}
                <li class="info"><span class="kind trial"><LucideIcon name="shield" size={22} /></span><span class="ctext">{t("activeGuide.trial", { area: campaign.trial })}</span></li>
              {/if}
              {#if (campaign?.passives_pending ?? 0) > 0}
                <li class="info"><span class="kind reward"><LucideIcon name="sparkles" size={22} /></span><span class="ctext">{t("activeGuide.passives", { count: campaign?.passives_pending ?? 0 })}</span></li>
              {/if}
            </ul>
          {/if}
        </section>
      {:else if campaign?.area}
        <!-- An area the guide has no data for (a hideout): a neutral line, never the zone left
             behind; every zone of the act stays markable below. -->
        <p class="x-sec away">{t("guide.campaign.notInGuide", { area: campaign.area })}</p>
      {/if}
      {#if next.length > 0}
        <ul class="zones">
          {#each next as zone (zone.area)}{@render zoneRow(zone, "next")}{/each}
        </ul>
      {/if}
      {#if later.length > 0}
        <button type="button" class="more" aria-expanded={showLater} onclick={() => (showLater = !showLater)}>
          <LucideIcon name={showLater ? "chevron-down" : "chevron-right"} size={18} />{t("guide.moreZones", { count: later.length })}
        </button>
        {#if showLater}
          <ul class="zones">
            {#each later as zone (zone.area)}{@render zoneRow(zone, "later")}{/each}
          </ul>
        {/if}
      {/if}
    </div>
  {:else}
    <div class="empty"><LucideIcon name="map" size={32} /><p>{t("guide.campaign.none")}</p></div>
  {/if}

  {#if current && canMark && !current.town}
    {#if current.checked}
      <button type="button" class="x-chip tap reopen" aria-pressed="true" onclick={() => markZone(current.area, false)}>
        <LucideIcon name="circle-check" size={20} />{t("guide.zoneDone")}
      </button>
    {:else}
      <button type="button" class="x-btn" data-testid="zone-done" onclick={() => finishZone(current)}>
        <LucideIcon name="circle-check" size={20} />{t("guide.zoneDone")}
      </button>
    {/if}
  {/if}

  {#if open.length > 0}
    <ul class="prompts" aria-label={t("activeGuide.open")}>
      {#each open as p (p.key)}
        {@const lines = promptLines(p)}
        <li class="x-between">
          <span class="ptext"><span>{lines[0]}</span>{#if lines[1]}<span class="x-sec">{lines[1]}</span>{/if}</span>
          <span class="pacts">
            <button type="button" class="icon" aria-label={t("activeGuide.done")} title={t("activeGuide.doneHint")} onclick={() => promptDone(p.key)}><LucideIcon name="check" size={20} /></button>
            <button type="button" class="icon" aria-label={t("activeGuide.dismiss")} title={t("activeGuide.dismissHint")} onclick={() => dismiss(p.key)}><LucideIcon name="x" size={20} /></button>
          </span>
        </li>
      {/each}
    </ul>
  {/if}
{/if}

<style>
  .away {
    margin: 0 0 var(--gap-2);
    font-size: var(--fs-body);
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--gap-3);
    padding: var(--gap-5) 0;
    color: var(--text-muted);
    text-align: center;
  }
  .empty p,
  .who {
    margin: 0;
    font-size: var(--fs-body);
    color: var(--text-2);
  }
  .who {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-2) var(--gap-3);
    margin: 0 0 var(--gap-4);
  }
  .tap {
    min-height: var(--tap);
  }
  .rings {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: var(--gap-1);
    margin: 0 0 var(--gap-4);
  }
  .ring {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    min-width: 0;
  }
  .ring svg {
    width: 100%;
    max-width: 54px;
    aspect-ratio: 1;
  }
  .ring .track {
    fill: none;
    stroke: var(--line);
    stroke-width: 5;
  }
  .ring.on .track {
    fill: var(--surface-2);
  }
  .ring .arc {
    fill: none;
    stroke: var(--primary-strong);
    stroke-width: 5;
    stroke-linecap: round;
  }
  .ring text {
    fill: var(--text-2);
    font-family: var(--font-display);
    font-weight: 700;
    font-size: 17px;
  }
  .ring.on text {
    fill: var(--primary-strong);
  }
  .ring .x-sec {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 100%;
  }
  .donebtn {
    padding: 0;
    background: none;
    border: 0;
    box-shadow: none;
    font-family: var(--font-ui);
    letter-spacing: 0;
  }
  .donebadge {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 2px;
    width: 100%;
    max-width: 54px;
    aspect-ratio: 1;
    font-size: var(--fs-body);
    color: var(--good);
    background: var(--good-bg);
    border: 1px solid rgb(159 208 166 / 0.6);
    border-radius: 50%;
  }
  .donebtn[aria-expanded="true"] .donebadge {
    box-shadow: 0 0 0 2px var(--good);
  }
  .stepper {
    position: relative;
    padding-left: 40px;
    margin: 0 0 var(--gap-3);
  }
  .rail {
    position: absolute;
    left: 15px;
    top: 14px;
    bottom: 14px;
    width: 2px;
    background: linear-gradient(var(--primary), var(--line) 60%);
  }
  .here {
    position: relative;
  }
  .node {
    position: absolute;
    left: -38px;
    top: 2px;
    width: 28px;
    height: 28px;
    border-radius: 50%;
    background: var(--btn-bg);
    box-shadow: 0 0 14px var(--glow);
  }
  .area {
    margin: 0;
    padding: 0;
    background: none;
    font-size: var(--fs-title);
    color: var(--primary-strong);
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .icon {
    flex: none;
    min-width: var(--tap);
    min-height: var(--tap);
    padding: 0;
    background: none;
    border: 0;
    box-shadow: none;
    color: var(--text-2);
  }
  .checks {
    list-style: none;
    margin: var(--gap-2) 0 0;
    padding: 4px var(--gap-3);
  }
  .checks.sub {
    margin: var(--gap-1) 0 var(--gap-2);
    padding: 0 0 0 var(--gap-2);
  }
  .checks > li + li {
    border-top: 1px solid var(--line-soft);
  }
  .cline,
  .checks .info {
    display: flex;
    align-items: center;
    gap: var(--gap-3);
    min-height: 54px;
    font-size: 1.125rem;
    cursor: pointer;
  }
  .checks .info {
    cursor: default;
  }
  .checks.sub .cline {
    min-height: var(--tap);
    font-size: var(--fs-body);
  }
  .box,
  .dot {
    appearance: none;
    flex: none;
    display: grid;
    place-items: center;
    margin: 0;
    background: var(--surface-sunken);
    border: 2px solid var(--line-strong);
    cursor: pointer;
  }
  .box {
    width: 32px;
    height: 32px;
    border-radius: 6px;
  }
  .box:checked {
    background: var(--btn-bg);
    border-color: var(--primary);
  }
  .box:checked::after {
    content: "";
    width: 9px;
    height: 16px;
    margin-top: -4px;
    border: solid var(--btn-ink);
    border-width: 0 3px 3px 0;
    transform: rotate(45deg);
  }
  .box:disabled,
  .dot:disabled {
    cursor: default;
    opacity: 0.6;
  }
  .box:focus-visible,
  .dot:focus-visible {
    outline: 2px solid var(--primary-strong);
    outline-offset: 2px;
  }
  .kind {
    flex: none;
    display: inline-grid;
    color: var(--primary-strong);
  }
  .kind.boss,
  .kind.danger {
    color: var(--red);
  }
  .ctext {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  li.done .ctext {
    color: var(--text-muted);
    text-decoration: line-through;
  }
  .zones {
    list-style: none;
    margin: var(--gap-2) 0 0;
    padding: 0;
  }
  .zone {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    position: relative;
  }
  .zline {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: var(--gap-3);
    min-height: 46px;
    font-size: 1.125rem;
    cursor: pointer;
  }
  .stepper .zone .dot {
    margin-left: -36px;
    margin-right: 12px;
  }
  .dot {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    border-color: var(--primary);
    background: var(--bg-solid, var(--surface-sunken));
  }
  .zone.later .dot,
  .zone.side .dot {
    border-color: var(--line-strong);
  }
  .zone.side .dot {
    border-style: dashed;
  }
  .dot:checked {
    background: var(--good-bg);
    border: 2px solid var(--good);
  }
  .dot:checked::after {
    content: "";
    width: 6px;
    height: 11px;
    margin-top: -3px;
    border: solid var(--good);
    border-width: 0 2px 2px 0;
    transform: rotate(45deg);
  }
  .zname {
    flex: 1;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .zone.later .zname,
  .zone.done .zname {
    color: var(--text-2);
  }
  .donelist {
    margin: 0 0 var(--gap-4);
    padding: 0 var(--gap-2);
    border: 1px solid var(--line);
    border-radius: var(--card-radius);
  }
  .todos {
    min-height: var(--tap);
    padding: 0 var(--gap-2);
    gap: 2px;
    font-family: var(--font-ui);
    font-size: var(--fs-body);
    color: var(--primary-strong);
    background: none;
    border: 0;
    box-shadow: none;
  }
  .zone > .checks.sub {
    flex-basis: 100%;
  }
  .more {
    min-height: var(--tap);
    margin-left: -36px;
    padding: 0;
    gap: var(--gap-3);
    font-family: var(--font-ui);
    font-size: var(--fs-body);
    font-weight: 400;
    color: var(--text-2);
    background: none;
    border: 0;
    box-shadow: none;
  }
  .reopen {
    width: 100%;
    justify-content: center;
    color: var(--good);
    border-color: rgb(159 208 166 / 0.6);
    background: var(--good-bg);
  }
  .prompts {
    list-style: none;
    margin: var(--gap-4) 0 0;
    padding: 0;
  }
  .prompts li {
    padding: var(--gap-1) 0;
    border-top: 1px solid var(--line-soft);
    font-size: var(--fs-body);
  }
  .ptext {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .pacts {
    display: flex;
    flex: none;
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
  }
</style>
