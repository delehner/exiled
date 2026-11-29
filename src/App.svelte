<script lang="ts">
  import { listen } from "@tauri-apps/api/event";
  import { invoke } from "@tauri-apps/api/core";
  import type { CheckEvent } from "./lib/types";

  let check = $state<CheckEvent | null>(null);
  let clickThrough = $state(false);

  $effect(() => {
    const unlisten = [
      listen<CheckEvent>("check", (e) => (check = e.payload)),
      listen<boolean>("click-through", (e) => (clickThrough = e.payload)),
    ];
    return () => unlisten.forEach((p) => p.then((f) => f()));
  });

  const hide = () => invoke("hide_overlay");
  const fmt = (n: number) => (n >= 100 ? n.toFixed(0) : n >= 1 ? n.toFixed(1) : n.toFixed(2));

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") hide();
  }
</script>

<svelte:window onkeydown={onKey} />

<main data-tauri-drag-region>
  <header data-tauri-drag-region>
    <span class="brand">exiled</span>
    {#if clickThrough}<span class="badge">click-through</span>{/if}
    <button onclick={hide} aria-label="Hide">×</button>
  </header>

  {#if !check}
    <p class="muted">Copy an item in game (Ctrl+C), then press <kbd>Alt</kbd>+<kbd>D</kbd>.</p>
  {:else if check.status === "not_an_item"}
    <p class="muted">The clipboard does not hold a Path of Exile item. Copy one with Ctrl+C first.</p>
  {:else}
    {@const item = check.item}
    <section class="item {item.rarity}">
      {#if item.name}<h1>{item.name}</h1>{/if}
      <h2>{item.base_type}</h2>
      <p class="meta">
        {item.item_class ?? ""}
        {#if item.item_level} · ilvl {item.item_level}{/if}
        {#if item.stack_size} · stack {item.stack_size.current}/{item.stack_size.max}{/if}
        {#if item.corrupted} · <span class="corrupted">corrupted</span>{/if}
      </p>
    </section>

    <section class="price">
      {#if check.status === "parsed"}
        <p class="muted">Looking up price…</p>
      {:else if check.status === "priced"}
        {@const q = check.quote}
        <p class="value">{fmt(q.value)} <span class="unit">{q.unit}</span></p>
        {#if q.low !== null && q.high !== null}
          <p class="muted">range {fmt(q.low)}–{fmt(q.high)} {q.unit}</p>
        {/if}
        <p class="source">
          {q.source} · {q.league}{#if q.volume !== null} · vol {q.volume}{/if}
        </p>
      {:else}
        <p class="muted">{check.reason}</p>
      {/if}
    </section>

    {#if item.modifiers.length}
      <ul class="mods">
        {#each item.modifiers as mod}
          {#each mod.lines as line}
            <li class={mod.kind}>
              {line.text}
              {#if mod.tier}<span class="tier">T{mod.tier}</span>{/if}
            </li>
          {/each}
        {/each}
      </ul>
    {/if}
  {/if}

  <footer>Not affiliated with or endorsed by Grinding Gear Games.</footer>
</main>

<style>
  :global(html, body) {
    margin: 0;
    background: transparent;
    font: 13px/1.4 system-ui, sans-serif;
    color: #e8e2d6;
    user-select: none;
  }
  main {
    margin: 8px;
    padding: 10px 12px;
    background: rgba(18, 16, 14, 0.94);
    border: 1px solid #5c4a32;
    border-radius: 8px;
    max-height: calc(100vh - 16px);
    overflow-y: auto;
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 8px;
  }
  .brand {
    font-weight: 600;
    color: #c8a46a;
    flex: 1;
  }
  .badge {
    font-size: 11px;
    padding: 1px 6px;
    border-radius: 4px;
    background: #3b2f1f;
  }
  button {
    background: none;
    border: none;
    color: inherit;
    font-size: 18px;
    cursor: pointer;
  }
  h1,
  h2 {
    margin: 0;
    font-size: 15px;
  }
  h2 {
    font-weight: 400;
  }
  .item.rare h1 { color: #e6d46a; }
  .item.unique h1, .item.unique h2 { color: #c9783a; }
  .item.magic h2 { color: #8888ff; }
  .item.currency h2 { color: #bba77a; }
  .meta,
  .muted,
  .source {
    color: #9a9080;
    margin: 4px 0;
  }
  .corrupted { color: #d24545; }
  .price {
    margin: 10px 0;
    padding: 8px 0;
    border-top: 1px solid #3b2f1f;
    border-bottom: 1px solid #3b2f1f;
  }
  .value {
    font-size: 22px;
    font-weight: 600;
    margin: 0;
  }
  .unit {
    font-size: 13px;
    font-weight: 400;
    color: #c8a46a;
  }
  .source { font-size: 11px; }
  .mods {
    list-style: none;
    padding: 0;
    margin: 0;
    color: #8f8fff;
  }
  .mods li { margin: 2px 0; }
  .mods .implicit, .mods .rune, .mods .enchant { color: #b0b0b0; }
  .tier {
    font-size: 10px;
    color: #9a9080;
    margin-left: 4px;
  }
  kbd {
    border: 1px solid #5c4a32;
    border-radius: 3px;
    padding: 0 4px;
  }
  footer {
    margin-top: 10px;
    font-size: 10px;
    color: #6f675b;
  }
</style>
