<script lang="ts">
  import Hint from "./Hint.svelte";
  import { t, type MessageKey } from "./i18n/index.svelte";
  import { textOf } from "./i18n/text";
  import { slotName } from "./i18n/names";
  // Vendor helper: a search string made from the build that the player pastes in the
  // game's vendor search box, so the game highlights the matching items.
  //
  // Policy (CLAUDE.md, ADR 0007): "Copy" writes our own text to the clipboard, once per
  // click; the player pastes it in the game. Only with the opt-in vendor search hotkey does
  // exiled paste it for them, once per key press (vendor_hotkey.rs, not here). It never reads
  // the screen and starts no trade search here.
  import { invoke } from "@tauri-apps/api/core";
  import type { VendorPreset, VendorSearch } from "./domain";

  const PRESETS: { id: VendorPreset; label: MessageKey }[] = [
    { id: "upgrades", label: "vendor.preset.upgrades" },
    { id: "crafting_bases", label: "vendor.preset.bases" },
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

  // The vendor search hotkey fills the game with this same selection (nothing is sent here).
  $effect(() => {
    invoke("set_vendor_selection", { preset, off: [...off[preset]] }).catch((e) =>
      console.warn("could not tell the vendor hotkey the selection", e),
    );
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

  const STATUS: Record<string, MessageKey> = {
    off: "vendor.status.off",
    over_limit: "vendor.status.noRoom",
  };
</script>

<section class="vendor" aria-labelledby="vendor-title">
  <h3 id="vendor-title">{t("vendor.title")} <Hint tip={t("vendor.intro")} /></h3>
  <div class="presets" role="radiogroup" aria-label={t("vendor.search")}>
    {#each PRESETS as p (p.id)}
      <button
        role="radio"
        aria-checked={preset === p.id}
        class:active={preset === p.id}
        onclick={() => {
          preset = p.id;
          copied = false;
        }}>{t(p.label)}</button
      >
    {/each}
  </div>

  {#if search}
    {#if search.text}
      <div class="result">
        <code>{search.text}</code>
        <button class="primary" onclick={copy} disabled={busy}>{copied ? t("vendor.copied") : t("vendor.copy")}</button>
      </div>
      <p class="muted">{t("vendor.characters", { length: search.length, limit: search.limit })}</p>
    {/if}
    {#each search.notes as note, i (i)}<p class="muted">{textOf(search.note_texts?.[i], note)}</p>{/each}
    {#if search.terms.length}
      <ul class="terms" aria-label={t("vendor.terms")}>
        {#each search.terms as term (term.id)}
          <li class:dim={term.status !== "included"}>
            <label title={term.pattern}>
              <input type="checkbox" checked={term.status !== "off"} onchange={() => toggle(term.id)} />
              {term.label}
              {#if term.role === "all"}<span class="tag">{t("vendor.filter")}</span>{/if}
              {#if term.slots.length && term.role === "any"}<span class="slots">{term.slots.map(slotName).join(", ")}</span>{/if}
              {#if STATUS[term.status]}<span class="tag">{t(STATUS[term.status])}</span>{/if}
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
