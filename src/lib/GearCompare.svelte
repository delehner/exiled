<script lang="ts">
  // The character's captured items next to the build's, slot by slot, with the stats the
  // current item is short of (stats and weights only, from the upgrades comparison). Memory
  // only: nothing is searched or read from the game here.
  import { invoke } from "@tauri-apps/api/core";
  import { t } from "./i18n/index.svelte";
  import { slotName } from "./i18n/names";
  import Chip from "./Chip.svelte";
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
          <dl>
            <dt>{t("cmp.current")}</dt>
            <dd class={r.current_rarity ?? ""}>{r.current ?? t("cmp.notCaptured")}</dd>
            <dt>{t("cmp.build")}</dt>
            <dd class={r.build_rarity ?? ""}>{r.build ?? "—"}</dd>
          </dl>
          {#if r.comparison}
            <p class="diff">
              {#if r.comparison.meets_target}
                <Chip tone="good" glyph="✓">{t("cmp.meets")}</Chip>
              {:else}
                {#each short(r) as d}
                  <Chip tone="caution" glyph="!">{d.template}: {fmt(d.candidate)} / {fmt(d.target)}</Chip>
                {/each}
              {/if}
            </p>
          {:else if r.build && !r.current}
            <p class="diff"><Chip tone="neutral" dashed>{t("cmp.missing")}</Chip></p>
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
  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 2px var(--space-2);
    margin: 4px 0;
    font-size: var(--fs-sm);
  }
  dt {
    color: var(--text-muted);
  }
  dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
  dd.rare {
    color: var(--r-rare);
  }
  dd.unique {
    color: var(--r-unique);
  }
  dd.magic {
    color: var(--r-magic);
  }
  .diff {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin: 0;
  }
</style>
