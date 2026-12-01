<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { t } from "./i18n/index.svelte";
  import Hint from "./Hint.svelte";
  import { actName, promptLines, taskText, type GuideState } from "./activeGuide";

  // The campaign step of the active guide (change `active-guide`) on the Guide tab: the act
  // the player is in, the zone they are in highlighted, and each zone's objectives checked
  // off from the game log (a zone counts as done once they went past it; the log has no
  // waypoint or quest lines). Read from get_active_guide and the `active-guide` event; the
  // open prompts (shown and still pending, also the ones a newer zone replaced on screen)
  // have the pill's ✓ and ✕.
  let state = $state<GuideState | null>(null);

  $effect(() => {
    invoke<GuideState>("get_active_guide")
      .then((s) => (state = s))
      .catch((e) => console.warn("could not read the active guide", e));
    const unlisten = listen<GuideState>("active-guide", (e) => (state = e.payload));
    return () => {
      unlisten.then((f) => f());
    };
  });

  const campaign = $derived(state?.campaign ?? null);
  const current = $derived(campaign?.zones.find((z) => z.current) ?? null);
  const open = $derived(campaign?.open ?? []);
  const done = (key: string) => invoke("active_guide_done", { key }).catch((e) => console.warn("could not mark it done", e));
  const dismiss = (key: string) => invoke("active_guide_dismiss", { key }).catch((e) => console.warn("could not dismiss it", e));
</script>

<section class="campaign" aria-labelledby="campaign-title">
  <div class="head">
    <h3 id="campaign-title">
      {t("guide.campaign.title")}{#if campaign?.act}<span class="act">&nbsp;· {actName(campaign.act)}</span>{/if}
    </h3>
    <Hint tip={t("guide.campaign.auto")} name={t("common.moreInfo")} />
  </div>
  {#if !state?.active}
    <p class="muted">{t("guide.campaign.off")}</p>
  {:else if !campaign || campaign.zones.length === 0}
    <p class="muted">{t("guide.campaign.none")}</p>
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
            <li>
              <span class="what">{promptLines(p).filter(Boolean).join(" — ")}</span>
              <button class="act" onclick={() => done(p.key)} title={t("activeGuide.doneHint")} aria-label={t("activeGuide.done")}>✓</button>
              <button class="act" onclick={() => dismiss(p.key)} title={t("activeGuide.dismissHint")} aria-label={t("activeGuide.dismiss")}>✕</button>
            </li>
          {/each}
        </ul>
      </div>
    {/if}
    <ol class="zones">
      {#each campaign.zones as zone (zone.area)}
        <li class:current={zone.current} class:done={zone.done} class:side={zone.side} class:town={zone.town} aria-current={zone.current ? "step" : undefined}>
          <span class="mark" aria-hidden="true">{zone.done ? "✓" : zone.current ? "▸" : "·"}</span>
          <span class="zone">
            <span class="name">
              {zone.area}
              {#if zone.current}<span class="here">{t("guide.campaign.here")}</span>{/if}
              {#if zone.side}<span class="tag">{t("guide.campaign.side")}</span>{/if}
              {#if zone.waypoint && !zone.town}<span class="tag wp" title={t("guide.campaign.waypoint")}>WP</span>{/if}
            </span>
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
    {#if current === null && campaign.area}
      <p class="muted small">{campaign.area}</p>
    {/if}
  {/if}
</section>

<style>
  .campaign {
    margin: 0 0 var(--space-3);
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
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
    gap: 2px;
  }
  .open li {
    display: flex;
    align-items: center;
    gap: var(--space-1);
    font-size: var(--fs-sm);
  }
  .open .what {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .open .act {
    flex: none;
    width: 22px;
    height: 22px;
    padding: 0;
    min-height: 0;
    line-height: 1;
    color: var(--text-muted);
    background: transparent;
    border: 1px solid var(--line);
    border-radius: 50%;
    cursor: pointer;
  }
  .open .act:hover {
    color: var(--text);
    border-color: var(--line-strong);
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
  .tag {
    font-size: var(--fs-2xs);
    padding: 0 4px;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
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
