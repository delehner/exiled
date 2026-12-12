<script lang="ts">
  // Ajustes › No jogo (change overlay-ia-personagem-hub, chunk C): the inventory icons (key,
  // calibration, remembered items), the active guide and its window, the launcher button;
  // "Restaurar padrões". Clearing the remembered items waits for the "Desfazer" toast to close
  // (`inventory_clear` has no way back), never a two-step confirm.
  import { invoke } from "@tauri-apps/api/core";
  import { t, type MessageKey } from "../i18n/index.svelte";
  import type { GuideLayout } from "../types";
  import InventoryKeyField from "../InventoryKeyField.svelte";
  import LucideIcon from "../ui/LucideIcon.svelte";
  import { offerUndo } from "../undo.svelte";
  import Row from "./Row.svelte";
  import Toggle from "./Toggle.svelte";
  import { RESET_KEYS, type SectionProps } from "./sections";

  let { settings, loaded, save, restore, patch }: SectionProps = $props();

  // Inventory icons (src-tauri/src/inventory.rs): remembered items and the calibration.
  let inventoryCount = $state(0);
  $effect(() => {
    invoke<number>("inventory_count")
      .then((n) => (inventoryCount = n))
      .catch(() => {});
  });

  function clearInventory() {
    const before = inventoryCount;
    inventoryCount = 0;
    offerUndo(
      t("settings.inventoryCleared"),
      () => {
        inventoryCount = before;
      },
      {
        commit: async () => {
          await invoke("inventory_clear").catch((e) => console.warn("could not clear the inventory icons", e));
        },
      },
    );
  }

  const calibrate = () => invoke("inventory_calibrate_start").catch((e) => console.warn("could not start the calibration", e));

  function resetCalibration() {
    invoke("inventory_calibration_reset")
      .then(() => patch({ ...settings, inventory_calibration: [] }))
      .catch((e) => console.warn("could not reset the calibration", e));
  }

  // The active guide's categories and cooldown steps (settings::ActiveGuideSettings).
  const GUIDE_CATEGORIES: { key: "zone" | "level" | "reminders" | "maps"; label: MessageKey }[] = [
    { key: "zone", label: "settings.activeGuide.zone" },
    { key: "level", label: "settings.activeGuide.level" },
    { key: "reminders", label: "settings.activeGuide.reminders" },
    { key: "maps", label: "settings.activeGuide.maps" },
  ];
  const GUIDE_COOLDOWNS = [30, 60, 90, 180, 300, 600, 900];

  // The zone guide window (change `guide-window`): its own commands save it, never `save`.
  function setLayout(layout: GuideLayout) {
    invoke<boolean>("hud_guide_layout", { layout })
      .then((ok) => {
        if (ok) patch({ ...settings, guide_window: { ...settings.guide_window, layout } });
      })
      .catch((err) => console.warn("could not change the guide layout", err));
  }
  const resetWindow = () => invoke("guide_window_reset").catch((err) => console.warn("could not reset the guide window", err));
</script>

<Row icon="list" label={t("settings.inventoryIcons")} labelFor="ig-icons">
  {#snippet more()}{t("settings.inventoryIcons.note")}{/snippet}
  <Toggle id="ig-icons" checked={settings.inventory_icons} disabled={!loaded} onchange={(on) => save({ ...settings, inventory_icons: on })} />
</Row>
{#if settings.inventory_icons}
  <div class="sub kfield">
    <InventoryKeyField label={t("settings.inventoryKey")} value={settings.inventory_key} disabled={!loaded} onsave={(key) => save({ ...settings, inventory_key: key })} />
  </div>
  <div class="sub acts">
    <button type="button" class="x-chip tap" disabled={!loaded} onclick={calibrate} title={t("settings.inventoryCalibrate.note")}>
      <LucideIcon name="sliders-horizontal" size={18} />{t("settings.inventoryCalibrate")}
    </button>
    {#if settings.inventory_calibration.length > 0}
      <button type="button" class="x-chip tap" onclick={resetCalibration}><LucideIcon name="undo-2" size={18} />{t("settings.inventoryCalibrate.reset")}</button>
    {/if}
    <button
      type="button"
      class="x-chip tap"
      disabled={inventoryCount === 0}
      onclick={clearInventory}
      title={t("settings.inventoryCount", { count: inventoryCount })}
      data-testid="clear-inventory"
    >
      <LucideIcon name="trash-2" size={18} />{t("settings.inventoryClear")}{#if inventoryCount > 0}<span class="x-badge">{inventoryCount}</span>{/if}
    </button>
  </div>
{/if}

<Row icon="map" label={t("settings.activeGuide")} labelFor="ig-guide">
  {#snippet more()}{t("settings.activeGuide.note")}{/snippet}
  <Toggle
    id="ig-guide"
    checked={settings.active_guide.enabled}
    disabled={!loaded}
    onchange={(on) => save({ ...settings, active_guide: { ...settings.active_guide, enabled: on } })}
  />
</Row>
{#if settings.active_guide.enabled}
  {#if !settings.log_enabled}<p class="warn">{t("settings.activeGuide.needsLog")}</p>{/if}
  {#each GUIDE_CATEGORIES as { key, label } (key)}
    <Row label={t(label)} labelFor="ig-guide-{key}" sub>
      <Toggle
        id="ig-guide-{key}"
        checked={settings.active_guide[key]}
        disabled={!loaded}
        onchange={(on) => save({ ...settings, active_guide: { ...settings.active_guide, [key]: on } })}
      />
    </Row>
  {/each}
  <Row label={t("settings.activeGuide.cooldown")} labelFor="ig-cooldown" sub>
    <select
      id="ig-cooldown"
      value={String(settings.active_guide.cooldown_secs)}
      disabled={!loaded}
      onchange={(e) => save({ ...settings, active_guide: { ...settings.active_guide, cooldown_secs: Number(e.currentTarget.value) } })}
    >
      {#each GUIDE_COOLDOWNS as secs (secs)}<option value={String(secs)}>{secs}</option>{/each}
    </select>
  </Row>
  <Row label={t("settings.guideWindow")} labelFor="ig-layout" sub>
    {#snippet more()}{t("settings.guideWindow.note")}{/snippet}
    <select id="ig-layout" value={settings.guide_window?.layout ?? "horizontal"} disabled={!loaded} onchange={(e) => setLayout(e.currentTarget.value as GuideLayout)}>
      <option value="horizontal">{t("settings.guideWindow.horizontal")}</option>
      <option value="vertical">{t("settings.guideWindow.vertical")}</option>
    </select>
  </Row>
  <div class="sub acts">
    <button type="button" class="x-chip tap" disabled={!loaded} onclick={resetWindow}>
      <LucideIcon name="refresh-cw" size={18} />{t("settings.guideWindow.reset")}
    </button>
  </div>
{/if}

<Row icon="radio" label={t("settings.launcher")} labelFor="ig-launcher">
  {#snippet more()}{t("settings.launcher.note")}{/snippet}
  <Toggle id="ig-launcher" checked={settings.launcher_enabled} disabled={!loaded} onchange={(on) => save({ ...settings, launcher_enabled: on })} />
</Row>

<button type="button" class="x-chip reset" disabled={!loaded} onclick={() => restore(RESET_KEYS.ingame ?? [])}>
  <LucideIcon name="undo-2" size={18} />{t("settings.hotkeys.reset")}
</button>

<style>
  .sub {
    padding-left: 34px;
  }
  .kfield {
    display: flex;
    align-items: center;
    gap: var(--gap-3);
    min-height: 52px;
  }
  .acts {
    display: flex;
    flex-wrap: wrap;
    gap: var(--gap-2);
    margin: var(--gap-1) 0 var(--gap-2);
  }
  .tap {
    min-height: var(--tap);
  }
  .warn {
    margin: var(--gap-1) 0;
    padding-left: 34px;
    font-size: var(--fs-body);
    color: var(--amber);
  }
  .reset {
    min-height: var(--tap);
    margin-top: var(--gap-4);
  }
</style>
