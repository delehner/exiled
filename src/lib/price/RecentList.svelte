<script lang="ts">
  import { t } from "../i18n/index.svelte";
  import Money from "../Money.svelte";
  import type { RecentItem } from "./recent";

  // "Recentes" (change overlay-ia-personagem-hub, B.4): name and stored price of the last priced
  // items, the rarity as the colour of the edge; a click reopens the stored result (no search).
  let {
    items,
    current,
    onpick,
  }: { items: RecentItem[]; current: string | null; onpick: (key: string) => void } = $props();
</script>

{#if items.length}
  <section class="recent" aria-labelledby="price-recent">
    <h3 class="x-cap" id="price-recent">{t("price.recent")}</h3>
    <ul>
      {#each items as r (r.key)}
        <li>
          <button
            type="button"
            class="row {r.check.item.rarity}"
            aria-current={r.key === current ? "true" : undefined}
            data-testid="price-recent-row"
            onclick={() => onpick(r.key)}
          >
            <span class="nm">{r.check.item.name ?? r.check.item.base_type}{#if r.check.item.stack_size && r.check.item.stack_size.current > 1}{" "}×{r.check.item.stack_size.current}{/if}</span>
            <span class="pr"><Money amount={r.check.quote.value} unit={r.check.quote.unit} /></span>
          </button>
        </li>
      {/each}
    </ul>
  </section>
{/if}

<style>
  .recent {
    margin: 0 0 var(--gap-4);
  }
  h3 {
    margin: 0 0 var(--gap-2);
    padding: 0;
    font-weight: 400;
    background: none;
  }
  ul {
    display: grid;
    gap: var(--gap-2);
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .row {
    --edge: var(--text-muted);
    display: flex;
    align-items: center;
    gap: var(--gap-3);
    width: 100%;
    min-height: 52px;
    padding: 0 var(--screen-pad);
    font-family: var(--font-ui);
    font-size: var(--fs-label);
    font-weight: 400;
    letter-spacing: 0;
    text-align: left;
    background: linear-gradient(180deg, var(--surface-2), var(--surface));
    border: 1px solid var(--line-strong);
    border-left: 4px solid var(--edge);
    border-radius: var(--card-radius);
  }
  .row.rare { --edge: var(--r-rare); }
  .row.unique { --edge: var(--r-unique); }
  .row.magic { --edge: var(--r-magic); }
  .row.currency { --edge: var(--r-currency); }
  .row[aria-current="true"] {
    border-color: var(--primary);
    border-left-color: var(--edge);
    background: var(--gold-bg);
  }
  .nm {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text);
  }
  .pr {
    font-family: var(--font-display);
    font-size: var(--fs-heading);
    font-weight: 700;
    color: var(--primary-strong);
  }
</style>
