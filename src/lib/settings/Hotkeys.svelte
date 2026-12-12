<script lang="ts">
  // Ajustes › Atalhos (change overlay-ia-personagem-hub, chunk C): every hotkey with what it does
  // and its key, each rebindable by a click (HotkeyField: the hotkeys pause while recording);
  // the vendor search key (on only with its toggle in Privacidade); the "Com F2" group of what
  // the price-check press also does; "Restaurar padrões".
  import { t, type MessageKey } from "../i18n/index.svelte";
  import { HOTKEY_ACTIONS, type F2Opens, type Hotkeys } from "../types";
  import HotkeyField from "../HotkeyField.svelte";
  import LucideIcon from "../ui/LucideIcon.svelte";
  import type { LucideName } from "../ui/lucide";
  import Row from "./Row.svelte";
  import Toggle from "./Toggle.svelte";
  import { HOTKEY_ICON, RESET_KEYS, type SectionProps } from "./sections";
  import type { Settings } from "../types";

  let { settings, loaded, save, restore }: SectionProps = $props();

  const saveHotkeys = (hotkeys: Hotkeys) => save({ ...settings, hotkeys });

  type Flag = "hotkey_check_price" | "hotkey_show_listings" | "hotkey_open_craft" | "hotkey_update_wealth";
  /** `sends`: a press runs one trade search (Privacidade's trade setting must be on). */
  const WITH_F2: { key: Flag; icon: LucideName; label: MessageKey; sends?: boolean }[] = [
    { key: "hotkey_check_price", icon: "coins", label: "settings.hotkeyActions.price", sends: true },
    { key: "hotkey_show_listings", icon: "list", label: "settings.hotkeyActions.listings", sends: true },
    { key: "hotkey_open_craft", icon: "hammer", label: "settings.hotkeyActions.craft" },
    { key: "hotkey_update_wealth", icon: "chart-pie", label: "settings.hotkeyActions.wealth" },
  ];
  const setFlag = (key: Flag, on: boolean) => save({ ...settings, [key]: on } as Settings);
</script>

<h3 class="x-title">{t("settings.hotkeys")}</h3>
<p class="how">{t("settings.hotkeys.howTo")}</p>

<div role="group" aria-label={t("settings.hotkeys")}>
  {#each HOTKEY_ACTIONS as { action, label } (action)}
    <HotkeyField {action} icon={HOTKEY_ICON[action]} label={t(label)} hotkeys={settings.hotkeys} disabled={!loaded} onsave={saveHotkeys} />
  {/each}
  <HotkeyField
    action="vendor_search"
    icon={HOTKEY_ICON.vendor_search}
    label={t("hotkey.label.vendorSearch")}
    hotkeys={settings.hotkeys}
    disabled={!loaded || !settings.vendor_hotkey}
    onsave={saveHotkeys}
  />
</div>

<p class="x-cap group">{t("settings.withKey", { key: settings.hotkeys.price_check ?? t("hotkey.label.priceCheck") })}</p>
<div role="group" aria-label={t("settings.hotkeyActions")}>
  {#each WITH_F2 as f (f.key)}
    <Row icon={f.icon} label={t(f.label)} labelFor="f2-{f.key}" note={f.sends ? t("settings.hotkeyActions.sends") : undefined} noteId="f2-{f.key}-note">
      {#if f.sends}<span class="x-badge amber"><LucideIcon name="signal" size={16} />{t("settings.tag.sends")}</span>{/if}
      <Toggle id="f2-{f.key}" checked={settings[f.key]} disabled={!loaded} describedby={f.sends ? `f2-${f.key}-note` : undefined} onchange={(on) => setFlag(f.key, on)} />
    </Row>
  {/each}
  <Row icon="eye" label={t("settings.f2Opens", { key: settings.hotkeys.price_check ?? t("hotkey.label.priceCheck") })} labelFor="f2-opens">
    {#snippet more()}{t("settings.f2Opens.note")}{/snippet}
    <select id="f2-opens" value={settings.f2_opens} disabled={!loaded} onchange={(e) => save({ ...settings, f2_opens: e.currentTarget.value as F2Opens })}>
      <option value="mini">{t("settings.f2Opens.mini")}</option>
      <option value="overlay">{t("settings.f2Opens.overlay")}</option>
    </select>
  </Row>
</div>

<button type="button" class="x-chip reset" disabled={!loaded} onclick={() => restore(RESET_KEYS.hotkeys ?? [])}>
  <LucideIcon name="undo-2" size={18} />{t("settings.hotkeys.reset")}
</button>

<style>
  .x-title {
    margin: var(--gap-2) 0 var(--gap-1);
    padding: 0;
    background: none;
  }
  .how {
    margin: 0 0 var(--gap-2);
    font-size: var(--fs-body);
    color: var(--text-2);
  }
  .group {
    margin: var(--gap-5) 0 0;
  }
  .reset {
    min-height: var(--tap);
    margin-top: var(--gap-4);
  }
</style>
