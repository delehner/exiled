<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { t } from "./i18n/index.svelte";
  import { checkPrice } from "./itemHubStore.svelte";
  import Hint from "./Hint.svelte";
  import LucideIcon from "./ui/LucideIcon.svelte";
  import type { Quote } from "./types";
  import NumberField from "./ui/NumberField.svelte";

  /** The highest pin the backend takes (pins.rs). */
  const PIN_MAX = 1_000_000;

  let { name, quote }: { name: string; quote: Quote } = $props();

  const UNITS = ["Exalted Orb", "Divine Orb"];
  let open = $state(false);
  let amount = $state<number | null>(null);
  let unit = $state("Exalted Orb");
  let error = $state<string | null>(null);
  const pinned = $derived(quote.source === "pin");

  async function save(value: number | null) {
    error = null;
    try {
      await invoke("set_price_pin", { name, value, unit });
      amount = null;
      open = false;
      await checkPrice();
    } catch (e) {
      error = String(e);
    }
  }

  function submit(e: SubmitEvent) {
    e.preventDefault();
    const value = amount;
    if (value === null || !Number.isFinite(value) || value <= 0) {
      error = t("pin.invalid");
      return;
    }
    void save(value);
  }
</script>

<div class="pin">
  <button
    type="button"
    class="edit"
    class:on={pinned}
    aria-label={t("pin.label")}
    title={t("pin.label")}
    aria-expanded={open}
    onclick={() => (open = !open)}><LucideIcon name="pencil" size={16} /></button
  >
  {#if open}
    <form onsubmit={submit}>
      <NumberField
        min={0}
        max={PIN_MAX}
        decimals={2}
        bind:value={amount}
        placeholder={t("pin.label")}
        aria-label={t("pin.label")}
        autocomplete="off"
      />
      <select bind:value={unit} aria-label={t("pin.unit")}>
        {#each UNITS as u (u)}<option value={u}>{u}</option>{/each}
      </select>
      <button type="submit" class="x-chip tap"><LucideIcon name="save" size={18} />{t("pin.save")}</button>
      {#if pinned}<button type="button" class="x-chip tap" onclick={() => save(null)}><LucideIcon name="undo-2" size={18} />{t("pin.clear")}</button>{/if}
      <Hint tip={t("pin.tip")} />
    </form>
  {/if}
</div>
{#if error}<p class="error" role="alert"><LucideIcon name="triangle-alert" size={18} />{error}</p>{/if}

<style>
  .pin {
    display: contents;
    font-size: var(--fs-body);
  }
  form {
    flex-basis: 100%;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: var(--gap-2);
    margin-top: var(--gap-2);
  }
  /* Inline in the source line: a round icon button, a little larger than the text. */
  .edit {
    display: inline-grid;
    place-items: center;
    width: 32px;
    height: 32px;
    min-height: 0;
    padding: 0;
    color: var(--text-2);
    background: var(--surface-2);
    border: 1px solid var(--line-strong);
    border-radius: 50%;
  }
  .tap {
    min-height: var(--tap);
  }
  form select {
    min-height: var(--tap);
    font-size: var(--fs-body);
  }
  .edit.on,
  .edit[aria-expanded="true"] {
    color: var(--primary);
    border-color: var(--primary);
  }
  form :global(input.num) {
    width: 10rem;
  }
  .error {
    flex-basis: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--gap-2);
    margin: 2px 0 0;
    font-size: var(--fs-body);
    color: var(--red);
  }
</style>
