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
  import LucideIcon from "./ui/LucideIcon.svelte";
  import Toggle from "./settings/Toggle.svelte";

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
  <div class="head">
    <h3 id="vendor-title" class="x-cap">{t("vendor.title")}</h3>
    <Hint tip={t("vendor.intro")} />
  </div>
  <div class="x-seg presets" role="group" aria-label={t("vendor.search")}>
    {#each PRESETS as p (p.id)}
      <button
        type="button"
        aria-pressed={preset === p.id}
        onclick={() => {
          preset = p.id;
          copied = false;
        }}>{t(p.label)}</button
      >
    {/each}
  </div>

  {#if search}
    {#if search.text}
      <code>{search.text}</code>
      <div class="result">
        <button type="button" class="x-chip tap" onclick={copy} disabled={busy}><LucideIcon name={copied ? "check" : "copy"} size={18} />{copied ? t("vendor.copied") : t("vendor.copy")}</button>
        <span class="x-sec">{t("vendor.characters", { length: search.length, limit: search.limit })}</span>
      </div>
    {/if}
    {#each search.notes as note, i (i)}<p class="x-sec">{textOf(search.note_texts?.[i], note)}</p>{/each}
    {#if search.terms.length}
      <!-- Each term a row like Ajustes (label, where it applies, the switch on the right). -->
      <ul class="terms" aria-label={t("vendor.terms")}>
        {#each search.terms as term (term.id)}
          <li class:dim={term.status !== "included"} title={term.pattern}>
            <label class="lbl" for="vt-{term.id}">
              <span class="name">{term.label}</span>
              {#if (term.slots.length && term.role === "any") || term.role === "all" || STATUS[term.status]}
                <span class="meta">
                  {#if term.slots.length && term.role === "any"}<span class="x-sec">{term.slots.map(slotName).join(", ")}</span>{/if}
                  {#if term.role === "all"}<span class="x-badge"><LucideIcon name="funnel" size={14} />{t("vendor.filter")}</span>{/if}
                  {#if STATUS[term.status]}<span class="x-badge amber">{t(STATUS[term.status])}</span>{/if}
                </span>
              {/if}
            </label>
            <Toggle id="vt-{term.id}" checked={term.status !== "off"} onchange={() => toggle(term.id)} />
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</section>

<style>
  .vendor {
    display: grid;
    gap: var(--gap-2);
    margin-top: var(--gap-3);
    font-size: var(--fs-body);
  }
  .head {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
  }
  h3.x-cap {
    margin: 0;
    padding: 0;
    background: none;
  }
  .presets {
    margin: 0;
  }
  p {
    margin: 0;
  }
  .result {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-2);
  }
  .tap {
    min-height: var(--tap);
  }
  code {
    display: block;
    padding: var(--gap-2) var(--gap-3);
    font-size: var(--fs-secondary);
    word-break: break-all;
    color: var(--text);
    background: var(--surface-sunken);
    border: 1px solid var(--line-strong);
    border-radius: var(--card-radius);
    user-select: text;
  }
  .terms {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .terms li {
    display: flex;
    align-items: center;
    gap: var(--gap-3);
    min-height: 52px;
    padding: var(--gap-1) 0;
    border-bottom: 1px solid var(--line-soft);
  }
  .terms li.dim .name {
    color: var(--text-muted);
  }
  .lbl {
    flex: 1;
    min-width: 0;
    display: grid;
    gap: 2px;
    cursor: pointer;
  }
  .name {
    font-size: var(--fs-body);
    color: var(--text);
    overflow-wrap: anywhere;
  }
  .meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-1) var(--gap-2);
  }
  .error {
    color: var(--red);
  }
</style>
