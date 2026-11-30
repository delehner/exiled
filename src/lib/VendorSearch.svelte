<script lang="ts">
  // Vendor helper: a search string made from the build that the player pastes in the
  // game's vendor search box, so the game highlights the matching items.
  //
  // Policy (CLAUDE.md, ADR 0007): "Copy" writes our own text to the clipboard, once per
  // click; the player pastes it in the game. exiled never types into the game, never reads
  // the screen and starts no trade search here.
  import { invoke } from "@tauri-apps/api/core";
  import type { VendorPreset, VendorSearch } from "./domain";

  const PRESETS: { id: VendorPreset; label: string }[] = [
    { id: "upgrades", label: "Upgrades for my build" },
    { id: "crafting_bases", label: "Good crafting bases" },
  ];

  let preset = $state<VendorPreset>("upgrades");
  /** Term ids the player turned off, per preset (this session only). */
  let off = $state<Record<VendorPreset, string[]>>({ upgrades: [], crafting_bases: [] });
  let search = $state<VendorSearch | null>(null);
  let error = $state<string | null>(null);
  let copied = $state(false);
  let busy = $state(false);

  $effect(() => {
    const p = preset;
    const o = [...off[p]];
    let stale = false;
    error = null;
    invoke<VendorSearch>("vendor_search", { preset: p, off: o })
      .then((s) => {
        if (!stale) search = s;
      })
      .catch((e) => {
        if (!stale) error = String(e);
      });
    return () => (stale = true);
  });

  function toggle(id: string) {
    const list = off[preset];
    off[preset] = list.includes(id) ? list.filter((x) => x !== id) : [...list, id];
    copied = false;
  }

  async function copy() {
    if (busy) return;
    busy = true;
    error = null;
    try {
      search = await invoke<VendorSearch>("copy_vendor_search", { preset, off: [...off[preset]] });
      copied = true;
    } catch (e) {
      error = String(e);
      copied = false;
    } finally {
      busy = false;
    }
  }

  const STATUS: Record<string, string> = {
    off: "off",
    over_limit: "no room",
  };
</script>

<section class="vendor" aria-labelledby="vendor-title">
  <h3 id="vendor-title">Vendor</h3>
  <p class="muted">
    Copy a search for the vendor window and paste it in its search box: the game highlights the matching items. exiled never types into the game.
  </p>
  <div class="presets" role="radiogroup" aria-label="Vendor search">
    {#each PRESETS as p (p.id)}
      <button
        role="radio"
        aria-checked={preset === p.id}
        class:active={preset === p.id}
        onclick={() => {
          preset = p.id;
          copied = false;
        }}>{p.label}</button
      >
    {/each}
  </div>

  {#if search}
    {#if search.text}
      <div class="result">
        <code>{search.text}</code>
        <button class="primary" onclick={copy} disabled={busy}>{copied ? "Copied" : "Copy"}</button>
      </div>
      <p class="muted">{search.length} / {search.limit} characters</p>
    {/if}
    {#each search.notes as note}<p class="muted">{note}</p>{/each}
    {#if search.terms.length}
      <ul class="terms" aria-label="Search terms">
        {#each search.terms as term (term.id)}
          <li class:dim={term.status !== "included"}>
            <label title={term.pattern}>
              <input type="checkbox" checked={term.status !== "off"} onchange={() => toggle(term.id)} />
              {term.label}
              {#if term.role === "all"}<span class="tag">filter</span>{/if}
              {#if term.slots.length && term.role === "any"}<span class="slots">{term.slots.join(", ")}</span>{/if}
              {#if STATUS[term.status]}<span class="tag">{STATUS[term.status]}</span>{/if}
            </label>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</section>

<style>
  .vendor {
    margin-top: 12px;
    padding-top: 6px;
    border-top: 1px solid var(--line);
  }
  h3 {
    margin: 4px 0;
    font-size: var(--fs-sm);
    color: var(--accent);
  }
  .muted {
    margin: 4px 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .error {
    margin: 4px 0;
    font-size: var(--fs-xs);
    color: var(--danger);
  }
  .presets {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin: 6px 0;
  }
  .presets button,
  .result button {
    padding: 1px 6px;
    font: inherit;
    font-size: var(--fs-sm);
    color: var(--text-muted);
    background: none;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    cursor: pointer;
  }
  .presets button.active,
  .result button.primary {
    color: var(--accent);
    border-color: var(--line-strong);
    background: var(--surface-active);
  }
  .result {
    display: flex;
    align-items: flex-start;
    gap: 6px;
  }
  code {
    flex: 1;
    padding: 4px 6px;
    font-size: var(--fs-xs);
    word-break: break-all;
    background: var(--surface);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    user-select: text;
  }
  .terms {
    list-style: none;
    margin: 4px 0;
    padding: 0;
    font-size: var(--fs-sm);
  }
  .terms li {
    margin: 2px 0;
  }
  .terms li.dim {
    color: var(--text-faint);
  }
  .slots,
  .tag {
    margin-left: 4px;
    font-size: var(--fs-2xs);
    color: var(--text-muted);
  }
  .tag {
    padding: 0 4px;
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
  }
</style>
