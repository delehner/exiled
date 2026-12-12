<script lang="ts">
  // Ajustes › Privacidade (change overlay-ia-personagem-hub, chunk C): every setting that sends
  // something, each with its "envia dados" badge and the short line of what it sends on
  // screen; the telemetry (TelemetryToggle, chunk A's file, mounted here as is: off by default,
  // on only through its terms screen) and where prices come from.
  import { t } from "../i18n/index.svelte";
  import Rich from "../i18n/Rich.svelte";
  import { TRADE_RANGE_MAX, TRADE_RANGE_MIN } from "../types";
  import TelemetryToggle from "../TelemetryToggle.svelte";
  import NumberField from "../ui/NumberField.svelte";
  import LucideIcon from "../ui/LucideIcon.svelte";
  import Row from "./Row.svelte";
  import Toggle from "./Toggle.svelte";
  import Hint from "../Hint.svelte";
  import type { SectionProps } from "./sections";

  let { settings, loaded, save }: SectionProps = $props();

  let rangeInput = $state<number | null>(null);
  $effect(() => {
    rangeInput = settings.trade_range_pct;
  });

  function onRange() {
    // NumberField commits a whole number in range, or the previous value when emptied.
    const n = rangeInput === null ? NaN : Math.round(rangeInput);
    if (!Number.isFinite(n)) {
      rangeInput = settings.trade_range_pct;
      return;
    }
    const clamped = Math.min(TRADE_RANGE_MAX, Math.max(TRADE_RANGE_MIN, n));
    rangeInput = clamped;
    if (clamped !== settings.trade_range_pct) save({ ...settings, trade_range_pct: clamped });
  }
</script>

{#snippet sends()}<span class="x-badge amber"><LucideIcon name="signal" size={16} />{t("settings.tag.sends")}</span>{/snippet}

<Row icon="search" label={t("settings.trade")} labelFor="pv-trade" note={t("settings.trade.short")} noteId="trade-note">
  {#snippet more()}<Rich text={t("settings.trade.note")}
      >{#snippet key()}{#if settings.hotkeys.price_check}(<kbd>{settings.hotkeys.price_check}</kbd>){/if}{/snippet}</Rich
    >{/snippet}
  {@render sends()}
  <Toggle id="pv-trade" checked={settings.trade_enabled} disabled={!loaded} describedby="trade-note" onchange={(on) => save({ ...settings, trade_enabled: on })} />
</Row>
{#if settings.trade_enabled}
  <Row label={t("settings.range")} labelFor="pv-range" sub>
    <NumberField id="pv-range" min={TRADE_RANGE_MIN} max={TRADE_RANGE_MAX} empty="previous" size={4} bind:value={rangeInput} disabled={!loaded} oncommit={onRange} />
    <span>%</span>
  </Row>
{/if}

<Row icon="copy" label={t("settings.copyItem")} labelFor="pv-copy" note={t("settings.copyItem.short")} noteId="copy-note">
  {#snippet more()}{t("settings.copyItem.note")}{/snippet}
  {@render sends()}
  <Toggle id="pv-copy" checked={settings.copy_item} disabled={!loaded} describedby="copy-note" onchange={(on) => save({ ...settings, copy_item: on })} />
</Row>

<Row icon="store" label={t("settings.vendorHotkey")} labelFor="pv-vendor" note={t("settings.vendorHotkey.short")} noteId="vendor-hotkey-note">
  {#snippet more()}{t("settings.vendorHotkey.note")}{/snippet}
  {@render sends()}
  <Toggle id="pv-vendor" checked={settings.vendor_hotkey} disabled={!loaded} describedby="vendor-hotkey-note" onchange={(on) => save({ ...settings, vendor_hotkey: on })} />
</Row>

<h3 class="x-title">{t("settings.telemetry")}</h3>
<TelemetryToggle detailed />

<!-- Where prices come from: a row with its (i), like the other Privacidade rows. -->
<div class="prices">
  <LucideIcon name="coins" size={22} />
  <span class="pl">{t("telemetry.prices")}</span>
  <Hint name={t("common.moreInfo")}>{t("settings.prices.disclosure")}</Hint>
</div>

<style>
  .x-title {
    margin: var(--gap-5) 0 var(--gap-2);
    padding: 0;
    background: none;
  }
  .prices {
    display: flex;
    align-items: center;
    gap: var(--gap-3);
    min-height: 52px;
    margin-top: var(--gap-2);
    border-top: 1px solid var(--line-soft);
  }
  .prices > :global(svg) {
    flex: none;
    color: var(--primary-strong);
  }
  .pl {
    flex: 1;
    min-width: 0;
    font-size: var(--fs-label);
    color: var(--text);
  }
</style>
