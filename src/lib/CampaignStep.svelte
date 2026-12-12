<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { t } from "./i18n/index.svelte";
  import Hint from "./Hint.svelte";
  import IconAction from "./ui/IconAction.svelte";
  import Row from "./ui/Row.svelte";
  import { openPicker } from "./pickerState.svelte";
  import { actName, HIGHLIGHT_GLYPH, HIGHLIGHT_KEYS, highlightText, promptLines, taskText, type GuideState } from "./activeGuide";

  // The campaign step of the active guide (change `active-guide`) on the Guide tab: the act
  // the player is in, the zone they are in highlighted, the zones the route is past, and
  // each zone's objectives checked only by the player's ✓ (change `guide-window`: nothing
  // is inferred from the route). Read from get_active_guide and the `active-guide` event; the
  // open prompts (shown and still pending, also the ones a newer zone replaced on screen)
  // have the pill's ✓ and ✕.
  let guideState = $state<GuideState | null>(null);

  $effect(() => {
    invoke<GuideState>("get_active_guide")
      .then((s) => (guideState = s))
      .catch((e) => console.warn("could not read the active guide", e));
    const unlisten = [
      listen<GuideState>("active-guide", (e) => (guideState = e.payload)),
      // Another character picked: its marks (the in-game window shows the same).
      listen("gear-changed", () => {
        invoke<GuideState>("get_active_guide")
          .then((s) => (guideState = s))
          .catch((e) => console.warn("could not read the active guide", e));
      }),
    ];
    return () => {
      unlisten.forEach((p) => p.then((f) => f()));
    };
  });

  const campaign = $derived(guideState?.campaign ?? null);
  const current = $derived(campaign?.zones.find((z) => z.current) ?? null);
  const open = $derived(campaign?.open ?? []);
  const done = (key: string) => invoke("active_guide_done", { key }).catch((e) => console.warn("could not mark it done", e));
  // The card of the place the player is in (change `guide-full-highlights`): every
  // highlight with a checkbox; a tick is kept for the active character (`active_guide_tick`).
  const place = $derived(campaign?.place ?? null);
  const tick = (id: string, done: boolean) =>
    invoke("active_guide_tick", { id, done }).catch((e) => console.warn("could not tick it", e));
  // The player's ✓ on any zone of the list, and its to-dos (change `guide-window`): the
  // same marks as the in-game window, for the confirmed character only.
  const markZone = (area: string, done: boolean) =>
    invoke("active_guide_mark_zone", { area, done }).catch((e) => console.warn("could not mark the zone", e));
  const canMark = $derived(campaign?.character_known ?? false);
  let openZone = $state<string | null>(null);
  const showInGame = () => invoke("active_guide_show").catch((e) => console.warn("could not show the zone guide", e));
  const dismiss = (key: string) => invoke("active_guide_dismiss", { key }).catch((e) => console.warn("could not dismiss it", e));
</script>

<section class="campaign" aria-labelledby="campaign-title">
  <div class="head">
    <h3 id="campaign-title">
      {t("guide.campaign.title")}{#if campaign?.act}<span class="act">&nbsp;· {actName(campaign.act)}</span>{/if}
    </h3>
    <Hint tip={t("guide.campaign.auto")} name={t("common.moreInfo")} />
  </div>
  {#if !guideState?.active}
    <p class="muted">{t("guide.campaign.off")}</p>
  {:else}
    {#if !canMark}
      <!-- No confirmed character: the state shows, nothing can be checked (change `guide-window`). -->
      <p class="who">
        <span>{t("guide.campaign.whoChecks")}</span>
        <button type="button" class="primary" onclick={openPicker}>{t("app.char.which")}</button>
      </p>
    {/if}
    {#if place}
      <div class="place" role="group" aria-labelledby="place-title">
        <div class="place-head">
          <h4 id="place-title" title={t("guide.place.hint")}>{t("guide.place.title", { area: place.area })}</h4>
          <!-- Brings the zone guide back in the game after ✕ (change `guide-window`). -->
          <button type="button" class="show" onclick={showInGame}>{t("activeGuide.showInGame")}</button>
        </div>
        <ul class="highlights">
          {#each place.highlights as h (h.id)}
            <li class:done={h.done}>
              <label>
                <input type="checkbox" checked={h.done} disabled={!canMark} onchange={(e) => tick(h.id, (e.currentTarget as HTMLInputElement).checked)} />
                <span class="glyph {h.kind}" title={t(HIGHLIGHT_KEYS[h.kind])} aria-hidden="true">{HIGHLIGHT_GLYPH[h.kind]}</span>
                <span class="sr">{t(HIGHLIGHT_KEYS[h.kind])}:</span>
                <span class="text">{highlightText(h)}</span>
              </label>
            </li>
          {/each}
        </ul>
      </div>
    {/if}
  {#if !campaign || campaign.zones.length === 0}
    {#if !place}<p class="muted">{t("guide.campaign.none")}</p>{/if}
  {:else}
    {#if campaign.trial || campaign.passives_pending > 0}
      <p class="pending">
        {#if campaign.trial}<span>{t("activeGuide.trial", { area: campaign.trial })}</span>{/if}
        {#if campaign.passives_pending > 0}<span>{t("activeGuide.passives", { count: campaign.passives_pending })}</span>{/if}
      </p>
    {/if}
    {#if open.length > 0}
      <div class="open" role="group" aria-label={t("activeGuide.open")}>
        <h4 title={t("activeGuide.openHint")}>{t("activeGuide.open")}</h4>
        <ul>
          {#each open as p (p.key)}
            {@const lines = promptLines(p)}
            <Row as="li" icon="guide" title={lines[0]} detail={lines[1] || undefined}>
              {#snippet actions()}
                <IconAction icon="check" tone="ok" label={t("activeGuide.done")} tip={t("activeGuide.doneHint")} onclick={() => done(p.key)} />
                <IconAction icon="close" label={t("activeGuide.dismiss")} tip={t("activeGuide.dismissHint")} onclick={() => dismiss(p.key)} />
              {/snippet}
            </Row>
          {/each}
        </ul>
      </div>
    {/if}
    <ol class="zones">
      {#each campaign.zones as zone (zone.area)}
        <li class:current={zone.current} class:done={zone.done} class:side={zone.side} class:town={zone.town} aria-current={zone.current ? "step" : undefined}>
          {#if zone.town}
            <span class="mark" aria-hidden="true">{zone.done ? "✓" : zone.current ? "▸" : "·"}</span>
          {:else}
            <input
              class="zone-check"
              type="checkbox"
              checked={zone.checked}
              disabled={!canMark}
              aria-label={t("guide.campaign.markZone", { area: zone.area })}
              title={t("guide.campaign.markZone", { area: zone.area })}
              onchange={(e) => markZone(zone.area, (e.currentTarget as HTMLInputElement).checked)}
            />
          {/if}
          <span class="zone">
            <span class="name">
              {zone.area}
              {#if zone.current}<span class="here">{t("guide.campaign.here")}</span>{/if}
              {#if zone.side}<span class="tag">{t("guide.campaign.side")}</span>{/if}
              {#if zone.waypoint && !zone.town}<span class="tag wp" title={t("guide.campaign.waypoint")}>WP</span>{/if}
            </span>
            {#if zone.highlights.length > 0 && !zone.current}
              {@const left = zone.highlights.filter((h) => !h.done).length}
              <button
                type="button"
                class="todos-toggle"
                aria-expanded={openZone === zone.area}
                onclick={() => (openZone = openZone === zone.area ? null : zone.area)}
              >
                {t("guide.campaign.todos", { left, count: zone.highlights.length })}
              </button>
              {#if openZone === zone.area}
                <ul class="highlights zone-todos">
                  {#each zone.highlights as h (h.id)}
                    <li class:done={h.done}>
                      <label>
                        <input type="checkbox" checked={h.done} disabled={!canMark} onchange={(e) => tick(h.id, (e.currentTarget as HTMLInputElement).checked)} />
                        <span class="glyph {h.kind}" title={t(HIGHLIGHT_KEYS[h.kind])} aria-hidden="true">{HIGHLIGHT_GLYPH[h.kind]}</span>
                        <span class="sr">{t(HIGHLIGHT_KEYS[h.kind])}:</span>
                        <span class="text">{highlightText(h)}</span>
                      </label>
                    </li>
                  {/each}
                </ul>
              {/if}
            {/if}
            {#if zone.tasks.length > 0}
              <ul class="tasks">
                {#each zone.tasks as item, i (i)}
                  <li class:done={item.done}>
                    <span class="box" aria-hidden="true">{item.done ? "☑" : "☐"}</span>
                    <span>{taskText(item.task)}</span>
                  </li>
                {/each}
              </ul>
            {/if}
          </span>
        </li>
      {/each}
    </ol>
    {#if current === null && campaign.area && !place}
      <!-- An area the guide has no data for (PoE 2 1.0's Acts 5 and 6, a hideout): a
           neutral line, never the step of the zone left behind. -->
      <p class="muted small">{t("guide.campaign.notInGuide", { area: campaign.area })}</p>
    {/if}
  {/if}
  {/if}
</section>

<style>
  .who {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-2);
    margin: var(--space-1) 0;
    font-size: var(--fs-sm);
    color: var(--text-muted);
  }
  .zone-check {
    margin: 0;
    flex: none;
    transform: translateY(2px);
    cursor: pointer;
  }
  .zone-check:disabled {
    cursor: default;
  }
  .todos-toggle {
    display: block;
    min-height: 0;
    margin: 2px 0 0;
    padding: 0;
    font-size: var(--fs-sm);
    color: var(--primary-strong);
    background: none;
    border: 0;
    cursor: pointer;
  }
  .todos-toggle:hover {
    text-decoration: underline;
  }
  .zone-todos {
    margin: 2px 0 var(--space-1);
  }
  .place-head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--space-2, 8px);
  }
  .place-head .show {
    flex: none;
  }
  .campaign {
    margin: 0 0 var(--space-3);
    padding: var(--ui-pad-y) var(--ui-pad-x) var(--ui-pad-x);
    border: 1px solid var(--ui-border-soft);
    border-radius: var(--ui-radius);
    background: var(--ui-surface);
  }
  .head {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  h3 {
    margin: 0;
  }
  .act {
    color: var(--text-muted);
    font-weight: 400;
  }
  .muted {
    color: var(--text-muted);
    margin: var(--space-1) 0 0;
  }
  .small {
    font-size: var(--fs-sm);
  }
  .pending {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    margin: var(--space-1) 0;
    color: var(--primary-strong);
    font-size: var(--fs-sm);
  }
  .open {
    margin: var(--space-1) 0 var(--space-2);
  }
  .place {
    margin: var(--space-2) 0;
    padding: var(--space-2);
    border: 1px solid var(--ui-border);
    border-radius: var(--ui-radius);
    background: var(--ui-surface-2, var(--ui-surface));
  }
  .place h4 {
    margin: 0 0 var(--space-1);
    font-size: var(--fs-sm);
  }
  .highlights {
    margin: 0;
    padding: 0;
    list-style: none;
    display: grid;
    gap: 2px;
  }
  .highlights label {
    display: flex;
    align-items: baseline;
    gap: var(--space-1);
    font-size: var(--fs-sm);
    cursor: pointer;
  }
  .highlights input {
    margin: 0;
    flex: none;
    transform: translateY(2px);
  }
  .highlights .done .text {
    color: var(--text-muted);
    text-decoration: line-through;
  }
  .glyph {
    flex: none;
    width: 14px;
    text-align: center;
    color: var(--primary-strong);
  }
  .glyph.danger,
  .glyph.boss {
    color: var(--danger, var(--text));
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
  }
  .open h4 {
    margin: 0 0 var(--space-1);
    font-size: var(--fs-sm);
    color: var(--text-muted);
    font-weight: 600;
  }
  .open ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--ui-stack);
  }
  .zones {
    list-style: none;
    margin: var(--space-2) 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .zones > li {
    display: flex;
    gap: var(--space-2);
    padding: 2px var(--space-2);
    border-radius: var(--radius-sm);
    border: 1px solid transparent;
  }
  .zones > li.current {
    border-color: var(--primary);
    background: color-mix(in srgb, var(--primary) 10%, var(--surface));
  }
  .zones > li.done .name {
    color: var(--text-muted);
  }
  .zones > li.side .name {
    font-style: italic;
  }
  .zones > li.town .name {
    color: var(--text-muted);
  }
  .mark {
    flex: none;
    width: 1em;
    text-align: center;
    color: var(--text-muted);
  }
  li.done > .mark {
    color: var(--success);
  }
  li.current > .mark {
    color: var(--primary-strong);
  }
  .zone {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .name {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  .here {
    font-size: var(--fs-xs);
    color: var(--primary-strong);
  }
  /* The site's tag (the same tokens as Chip). */
  .tag {
    font-family: var(--ui-tag-font);
    font-size: var(--fs-2xs);
    font-weight: var(--ui-tag-weight);
    letter-spacing: var(--ui-tag-tracking);
    text-transform: var(--ui-tag-case);
    padding: 0 5px;
    border: 1px dashed var(--line-strong);
    border-radius: var(--ui-radius-tag);
    color: var(--text-muted);
    font-style: normal;
  }
  .tasks {
    list-style: none;
    margin: 2px 0 0;
    padding: 0;
    font-size: var(--fs-sm);
  }
  .tasks li {
    display: flex;
    gap: 6px;
  }
  .tasks li.done {
    color: var(--text-muted);
    text-decoration: line-through;
  }
  .tasks li.done .box {
    color: var(--success);
    text-decoration: none;
  }
</style>
