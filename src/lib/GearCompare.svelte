<script lang="ts">
  // The character's captured items next to the build's, slot by slot, with the stats the
  // current item is short of (stats and weights only, from the upgrades comparison). Memory
  // only: nothing is searched or read from the game here.
  import { invoke } from "@tauri-apps/api/core";
  import { t } from "./i18n/index.svelte";
  import { slotName } from "./i18n/names";
  import Chip from "./ui/Chip.svelte";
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
  <h3 id="cmp-title">{t("cmp.title")}</h3>
  {#if !loaded}
    <p class="muted">{t("common.loading")}</p>
  {:else if rows.length === 0}
    <p class="muted">{t("cmp.empty")}</p>
  {:else}
    <ul>
      {#each rows as r (r.slot)}
        <li>
          <strong class="slot">{slotName(r.slot)}</strong>
          <span class="pair">
            <span class="cur {r.current_rarity ?? ''}"><span class="sr">{t("cmp.current")}: </span>{r.current ?? t("cmp.notCaptured")}</span>
            <span class="arrow" aria-hidden="true">→</span>
            <span class="bld {r.build_rarity ?? ''}"><span class="sr">{t("cmp.build")}: </span>{r.build ?? "—"}</span>
          </span>
          {#if r.comparison}
            <span class="diff">
              {#if r.comparison.meets_target}
                <Chip tone="ok" glyph="✓">{t("cmp.meets")}</Chip>
              {:else}
                {#each short(r) as d}
                  <Chip tone="warn" glyph="!" caps={false}>{d.template}: {fmt(d.candidate)} / {fmt(d.target)}</Chip>
                {/each}
              {/if}
            </span>
          {:else if r.build && !r.current}
            <span class="diff"><Chip tone="neutral" dashed>{t("cmp.missing")}</Chip></span>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .cmp {
    display: grid;
    gap: var(--space-2);
  }
  h3 {
    margin: 0;
    font-family: var(--font-display);
    color: var(--heading-fg);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: var(--space-2);
  }
  li {
    padding: var(--space-2);
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius);
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 2px var(--space-2);
  }
  .pair {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--space-1) var(--space-2);
    font-size: var(--fs-sm);
    overflow-wrap: anywhere;
  }
  .arrow {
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
    gap: 4px;
    flex-basis: 100%;
  }
</style>
