<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { t } from "./i18n/index.svelte";
  import { checkPrice } from "./itemHubStore.svelte";
  import Hint from "./Hint.svelte";
  import type { Quote } from "./types";

  let { name, quote }: { name: string; quote: Quote } = $props();

  const UNITS = ["Exalted Orb", "Divine Orb"];
  let amount = $state("");
  let unit = $state("Exalted Orb");
  let error = $state<string | null>(null);
  const pinned = $derived(quote.source === "pin");

  async function save(value: number | null) {
    error = null;
    try {
      await invoke("set_price_pin", { name, value, unit });
      amount = "";
      await checkPrice();
    } catch (e) {
      error = String(e);
    }
  }

  function submit(e: SubmitEvent) {
    e.preventDefault();
    const value = Number(amount.replace(",", "."));
    if (!Number.isFinite(value) || value <= 0) {
      error = t("pin.invalid");
      return;
    }
    void save(value);
  }
</script>

<form class="pin" onsubmit={submit}>
  <label>
    <span>{t("pin.label")}</span>
    <input type="text" inputmode="decimal" bind:value={amount} autocomplete="off" />
  </label>
  <select bind:value={unit} aria-label={t("pin.unit")}>
    {#each UNITS as u (u)}<option value={u}>{u}</option>{/each}
  </select>
  <button type="submit">{t("pin.save")}</button>
  {#if pinned}<button type="button" onclick={() => save(null)}>{t("pin.clear")}</button>{/if}
  <Hint tip={t("pin.tip")} />
</form>
{#if error}<p class="error" role="alert">{error}</p>{/if}

<style>
  .pin {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    gap: var(--space-2);
    justify-content: center;
    margin-top: var(--space-2);
    font-size: var(--fs-sm);
  }
  label {
    display: grid;
    gap: 2px;
    color: var(--text-muted);
  }
  input {
    width: 7rem;
  }
  .error {
    margin: 2px 0 0;
    text-align: center;
    font-size: var(--fs-xs);
    color: var(--danger, var(--accent));
  }
</style>
