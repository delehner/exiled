<script lang="ts">
  // The character's captured items next to the build's, slot by slot, with the stats the
  // current item is short of (stats and weights only, from the upgrades comparison). Memory
  // only: nothing is searched or read from the game here.
  import { invoke } from "@tauri-apps/api/core";
  import { t } from "./i18n/index.svelte";
  import { slotName } from "./i18n/names";
  import LucideIcon from "./ui/LucideIcon.svelte";
  import { slotIcon } from "./character/slots";
  import { gear } from "./gear.svelte";
  import type { SlotCompare } from "./types";

  let rows = $state<SlotCompare[]>([]);
  let loaded = $state(false);
  const key = $derived(`${gear.info?.active ?? ""}:${gear.info?.characters.find((c) => c.name === gear.info?.active)?.updated_at ?? 0}`);

  $effect(() => {
    void key;
    invoke<SlotCompare[]>("compare_gear")
      .then((r) => (rows = r))
      .catch((e) => console.warn("could not compare the gear", e))
      .finally(() => (loaded = true));
  });

  const MAX_SHORT = 3;
  function short(r: SlotCompare) {
    return (r.comparison?.deltas ?? []).filter((d) => d.target !== null && (d.candidate ?? 0) < d.target).slice(0, MAX_SHORT);
  }
  const fmt = (n: number | null) => (n === null ? "0" : `${Math.round(n * 10) / 10}`);
</script>

<section class="cmp" aria-labelledby="cmp-title">
  <h3 id="cmp-title" class="x-cap">{t("cmp.title")}</h3>
  {#if !loaded}
    <p class="x-sec">{t("common.loading")}</p>
  {:else if rows.length === 0}
    <p class="x-card empty"><LucideIcon name="arrow-left-right" size={22} /><span>{t("cmp.empty")}</span></p>
  {:else}
    <!-- One card per slot like Melhorias (A-04): slot icon, current → build at 16 px, the
         stats the current item is short of as amber badges, "atende" as a good badge. -->
    <ul>
      {#each rows as r (r.slot)}
        <li class="x-card">
          <div class="x-row">
            <span class="box" aria-hidden="true"><LucideIcon name={slotIcon(r.slot)} size={26} stroke={1.6} /></span>
            <div class="what">
              <p class="slot">{slotName(r.slot)}</p>
              <p class="pair">
                <span class="cur {r.current_rarity ?? ''}" class:none={!r.current}><span class="sr">{t("cmp.current")}: </span>{r.current ?? t("cmp.notCaptured")}</span>
                <LucideIcon name="arrow-right" size={16} />
                <span class="bld {r.build_rarity ?? ''}"><span class="sr">{t("cmp.build")}: </span>{r.build ?? "—"}</span>
              </p>
            </div>
          </div>
          {#if r.comparison}
            <p class="diff">
              {#if r.comparison.meets_target}
                <span class="x-badge good"><LucideIcon name="check" size={16} />{t("cmp.meets")}</span>
              {:else}
                {#each short(r) as d}
                  <span class="x-badge amber" title={d.template}><LucideIcon name="trending-down" size={16} /><span class="ell">{d.template}</span>{": "}{fmt(d.candidate)}/{fmt(d.target)}</span>
                {/each}
              {/if}
            </p>
          {:else if r.build && !r.current}
            <p class="diff"><span class="x-badge"><LucideIcon name="circle-dashed" size={16} />{t("cmp.missing")}</span></p>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .cmp {
    display: grid;
    gap: var(--gap-3);
  }
  h3.x-cap {
    margin: var(--gap-2) 0 0;
    padding: 0;
    background: none;
  }
  p {
    margin: 0;
  }
  .empty {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    font-size: var(--fs-body);
    color: var(--text-2);
  }
  .empty :global(svg) {
    flex: none;
    color: var(--primary-strong);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: var(--gap-2);
  }
  li {
    display: grid;
    gap: var(--gap-2);
  }
  .box {
    flex: none;
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    color: var(--primary-strong);
    background: var(--surface-sunken);
    border: 1px solid var(--line-strong);
    border-radius: var(--card-radius);
  }
  .what {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 2px;
  }
  .slot {
    font-size: var(--fs-label);
    font-weight: 700;
    color: var(--text);
  }
  .pair {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-1) var(--gap-2);
    font-size: var(--fs-body);
    overflow-wrap: anywhere;
    color: var(--text-2);
  }
  .pair :global(svg) {
    flex: none;
    color: var(--text-muted);
  }
  .none {
    color: var(--text-muted);
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
  .rare {
    color: var(--r-rare);
  }
  .unique {
    color: var(--r-unique);
  }
  .magic {
    color: var(--r-magic);
  }
  .diff {
    display: flex;
    flex-wrap: wrap;
    gap: var(--gap-1);
  }
  .diff .x-badge {
    max-width: 100%;
  }
  .ell {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
