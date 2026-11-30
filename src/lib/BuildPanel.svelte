<script lang="ts">
  import { currentHotkeys } from "./hotkeys.svelte";
  // The imported Path of Building (PoE 2) build: paste the export code, see the class,
  // skills and items per slot, and price it (BuildCostPanel). The code is pasted by the
  // player (Ctrl+V in the text box); build site links are not opened.
  import { invoke } from "@tauri-apps/api/core";
  import { SETTINGS_EVENT, type BuildSummary, type Settings } from "./types";
  import BuildCostPanel from "./BuildCostPanel.svelte";
  import { navigate } from "./nav.svelte";

  let { clickThrough, onopensettings }: { clickThrough: boolean; onopensettings: () => void } = $props();

  let build = $state<BuildSummary | null>(null);
  let loaded = $state(false);
  let importing = $state(false);
  let changing = $state(false);
  let code = $state("");
  let error = $state<string | null>(null);
  let tradeEnabled = $state(false);

  $effect(() => {
    invoke<BuildSummary | null>("get_build")
      .then((b) => (build = b))
      .catch((e: unknown) => (error = String(e)))
      .finally(() => (loaded = true));
    invoke<Settings>("get_settings")
      .then((s) => (tradeEnabled = s.trade_enabled))
      .catch((e) => console.warn("could not read settings", e));
    // The settings panel can be open next to this view.
    const onSettings = (e: Event) => (tradeEnabled = (e as CustomEvent<Settings>).detail.trade_enabled);
    window.addEventListener(SETTINGS_EVENT, onSettings);
    return () => window.removeEventListener(SETTINGS_EVENT, onSettings);
  });

  async function importCode() {
    if (!code.trim() || importing) return;
    importing = true;
    error = null;
    try {
      build = await invoke<BuildSummary>("import_build", { code });
      code = "";
      changing = false;
    } catch (e: unknown) {
      error = String(e);
    } finally {
      importing = false;
    }
  }

  async function clear() {
    error = null;
    try {
      await invoke("clear_build");
      build = null;
      changing = false;
    } catch (e: unknown) {
      error = String(e);
    }
  }

  const header = $derived(
    build ? [build.class_name, build.ascendancy, build.level ? `level ${build.level}` : null].filter(Boolean).join(" · ") : "",
  );
</script>

<section class="build" aria-labelledby="build-title">
  <h2 id="build-title">Build</h2>

  {#if !loaded}
    <p class="muted">Loading…</p>
  {:else if !build || changing}
    <label for="pob-code" class="muted">
      Paste a Path of Building (PoE 2) export code (Import/Export Build → Copy). Links such as pobb.in or poe.ninja are not
      opened: paste the code itself.
    </label>
    <textarea
      id="pob-code"
      bind:value={code}
      rows="4"
      spellcheck="false"
      autocomplete="off"
      placeholder="eNrtfVlz4ziS..."
      disabled={clickThrough || importing}
    ></textarea>
    <div class="actions">
      <button class="primary" onclick={importCode} disabled={clickThrough || importing || !code.trim()}>
        {importing ? "Importing…" : "Import"}
      </button>
      {#if build}<button onclick={() => (changing = false)}>Back</button>{/if}
    </div>
    {#if clickThrough}
      <p class="muted">Click-through is on: {#if currentHotkeys.click_through}press <kbd>{currentHotkeys.click_through}</kbd> (or open the overlay from the tray) to paste{:else}open the overlay from the tray to paste{/if}.</p>
    {/if}
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if build && !changing}
    <p class="head">{header || "Unknown class"}</p>
    {#if build.main_skill}<p class="muted">Main skill: <span class="skill">{build.main_skill}</span></p>{/if}
    <div class="actions">
      <button onclick={() => (changing = true)}>Change build</button>
      <button onclick={clear}>Remove</button>
    </div>

    <details>
      <summary>Skills ({build.skill_groups.length} groups)</summary>
      <ul class="groups">
        {#each build.skill_groups as group}
          <li class:main={group.main} class:off={!group.enabled}>
            <span class="skill">{group.skills.join(", ") || group.label || "—"}</span>
            {#if group.main}<span class="tag">main</span>{/if}
            {#if group.slot}<span class="tag">{group.slot}</span>{/if}
            {#if group.supports.length}<span class="supports">{group.supports.join(", ")}</span>{/if}
          </li>
        {/each}
      </ul>
    </details>

    <details open>
      <summary>Items ({build.equipment.length})</summary>
      <ul class="items">
        {#each build.equipment as eq (eq.item_id)}
          <li>
            <span class="slot">{eq.slots.join(" / ")}</span>
            <span class="name {eq.item?.rarity ?? ''}">{eq.name}</span>
            {#if eq.item?.name && eq.item.base_type}<span class="base">{eq.item.base_type}</span>{/if}
            <span class="links">
              <button class="link" onclick={() => navigate({ view: "upgrades", slot: eq.slots[0] })}>Upgrades</button>
              {#if eq.item && eq.item.rarity !== "unique"}
                <button class="link" onclick={() => navigate({ view: "craft", target: { kind: "slot", slot: eq.slots[0] } })}
                  >Craft</button
                >
              {/if}
            </span>
          </li>
        {/each}
      </ul>
    </details>

    <BuildCostPanel {clickThrough} {tradeEnabled} {onopensettings} />
  {/if}
</section>

<style>
  .build {
    margin-bottom: 8px;
  }
  h2 {
    margin: 0 0 6px;
    font-size: var(--fs-md);
    color: var(--accent);
  }
  .muted {
    display: block;
    margin: 4px 0;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .head {
    margin: 2px 0;
    font-size: var(--fs-lg);
    font-weight: 600;
  }
  textarea {
    box-sizing: border-box;
    width: 100%;
    margin: 4px 0;
    padding: 4px;
    font: var(--fs-xs)/1.3 ui-monospace, monospace;
    color: var(--text);
    background: var(--surface);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    resize: vertical;
    user-select: text;
  }
  textarea:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 0;
  }
  .actions {
    display: flex;
    gap: 6px;
    margin: 6px 0;
  }
  button {
    padding: 2px 8px;
    font: inherit;
    font-size: var(--fs-sm);
    color: var(--text);
    background: var(--surface-active);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    cursor: pointer;
  }
  button.primary {
    color: var(--accent);
    background: var(--chip-bg);
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  .error {
    margin: 4px 0;
    font-size: var(--fs-xs);
    color: var(--danger);
  }
  details {
    margin: 6px 0;
    font-size: var(--fs-sm);
  }
  summary {
    cursor: pointer;
    color: var(--accent);
  }
  summary:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }
  ul {
    list-style: none;
    margin: 4px 0 0;
    padding: 0;
  }
  li {
    margin: 3px 0;
  }
  .groups li.off {
    opacity: 0.5;
  }
  .groups li.main .skill {
    color: var(--accent);
  }
  .skill {
    font-weight: 600;
  }
  .supports {
    display: block;
    font-size: var(--fs-2xs);
    color: var(--text-faint);
  }
  .items li {
    display: grid;
    grid-template-columns: 76px 1fr auto;
    grid-template-areas: "slot name links" "slot base links";
    align-items: center;
    column-gap: var(--space-2);
    margin: 0;
    padding: 5px 0;
    border-bottom: 1px solid var(--line);
  }
  .items .slot {
    grid-area: slot;
    align-self: start;
    padding-top: 2px;
    font-size: var(--fs-2xs);
    letter-spacing: var(--label-tracking);
    text-transform: var(--label-transform);
    color: var(--text-muted);
  }
  .items .name {
    grid-area: name;
    font-weight: 500;
  }
  .items .base {
    grid-area: base;
    font-size: var(--fs-xs);
    color: var(--text-muted);
  }
  .items .links {
    grid-area: links;
    margin: 0;
  }
  .tag {
    font-size: var(--fs-2xs);
    margin-left: 4px;
    padding: 0 4px;
    border-radius: var(--radius-sm);
    background: var(--chip-bg);
    color: var(--text-muted);
  }
  .links {
    display: flex;
    gap: 4px;
    margin-top: 2px;
  }
  button.link {
    padding: 1px 7px;
    font-size: var(--fs-xs);
    color: var(--link-fg);
    background: var(--chip-bg);
    border-color: var(--chip-line);
  }
  .name.rare { color: var(--r-rare); }
  .name.unique { color: var(--r-unique); }
  .name.magic { color: var(--r-magic); }
  kbd {
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-sm);
    padding: 0 3px;
  }
</style>
