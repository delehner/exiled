<script lang="ts">
  // Ajustes (change overlay-ia-personagem-hub, chunk C): a labelled grid of six sections (Geral,
  // Atalhos, No jogo, Privacidade, IA, Sobre) tied to the route's `section`, one section on
  // screen at a time. This file holds the settings, loads them once and saves each change at
  // once (`set_settings`); the sections (src/lib/settings/) only call `save` and `restore`.
  import { saveSettings } from "./settingsSave";
  import { t } from "./i18n/index.svelte";
  import { setLocale } from "./i18n/index.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { DEFAULT_SETTINGS, SETTINGS_EVENT, type LeagueList, type Settings } from "./types";
  import { trackSettingsChange } from "./telemetry";
  import { nav, navigate } from "./nav.svelte";
  import { offerUndo } from "./undo.svelte";
  import LucideIcon from "./ui/LucideIcon.svelte";
  import { pick, sameAs, SECTIONS, sectionOf } from "./settings/sections";
  import General from "./settings/General.svelte";
  import Hotkeys from "./settings/Hotkeys.svelte";
  import InGame from "./settings/InGame.svelte";
  import Privacy from "./settings/Privacy.svelte";
  import Assistant from "./settings/Assistant.svelte";
  import About from "./settings/About.svelte";

  interface Props {
    /** Called with the settings once loaded and after each save. */
    onchange?: (settings: Settings) => void;
  }

  let { onchange }: Props = $props();

  let settings = $state<Settings>({ ...DEFAULT_SETTINGS });
  let loaded = $state(false);
  let error = $state<string | null>(null);

  const errorText = (e: unknown) => (e instanceof Error ? e.message : String(e));

  /** The league set here until the trade site stopped listing it (it ended): the backend
   * moved the setting back to automatic, so no save may write it back (either reply first). */
  let endedLeague: string | null = null;
  const dropEnded = (s: Settings): Settings =>
    endedLeague && s.league?.toLowerCase() === endedLeague.toLowerCase() ? { ...s, league: null } : s;

  $effect(() => {
    invoke<LeagueList>("get_leagues")
      .then((l) => {
        endedLeague = l.ended;
        settings = dropEnded(settings);
      })
      .catch(() => {});
    invoke<Settings>("get_settings")
      .then((s) => {
        settings = dropEnded(s);
        onchange?.(settings);
      })
      .catch((e: unknown) => (error = t("settings.loadFailed", { reason: errorText(e) })))
      .finally(() => (loaded = true));
  });

  /** Saves `next`; false (and the previous settings back) when the save failed. */
  async function save(next: Settings): Promise<boolean> {
    const previous = settings;
    settings = next;
    try {
      const saved = await saveSettings(previous, next);
      // A newer save started meanwhile: its answer is the one shown (the latest wins).
      if (saved === null) return true;
      settings = saved;
      trackSettingsChange(previous as unknown as Record<string, unknown>, settings as unknown as Record<string, unknown>);
      window.dispatchEvent(new CustomEvent<Settings>(SETTINGS_EVENT, { detail: $state.snapshot(settings) }));
      error = null;
      onchange?.(settings);
      return true;
    } catch (e: unknown) {
      settings = previous;
      error = t("settings.saveFailed", { reason: errorText(e) });
      return false;
    }
  }

  /** Puts the local copy right without saving (commands that save on their own). */
  function patch(next: Settings) {
    settings = next;
  }

  /** "Restaurar padrões" of a section: saved at once, with "Desfazer". */
  async function restore(keys: (keyof Settings)[]) {
    if (sameAs(settings, DEFAULT_SETTINGS, keys)) return;
    const before = pick($state.snapshot(settings) as Settings, keys);
    if (keys.includes("ui_language")) setLocale(DEFAULT_SETTINGS.ui_language);
    if (!(await save({ ...settings, ...pick(DEFAULT_SETTINGS, keys) }))) {
      if (keys.includes("ui_language")) setLocale(settings.ui_language);
      return;
    }
    offerUndo(
      t("settings.restored"),
      async () => {
        if (keys.includes("ui_language")) setLocale(before.ui_language ?? null);
        await save({ ...settings, ...before });
      },
      { icon: "undo-2" },
    );
  }

  const section = $derived(sectionOf(nav.route.view === "settings" ? nav.route.section : undefined));
  const ctx = $derived({ settings, loaded, save, restore, patch });
</script>

<section id="settings" class="settings" aria-labelledby="settings-title">
  <h2 id="settings-title" class="sr">{t("settings.title")}</h2>
  <nav class="grid" aria-label={t("settings.jump")}>
    {#each SECTIONS as s (s.id)}
      <button
        type="button"
        class="tile"
        aria-current={section === s.id ? "page" : undefined}
        onclick={() => navigate({ view: "settings", section: s.id })}
        data-testid="settings-{s.id}"
      >
        <LucideIcon name={s.icon} size={24} stroke={1.75} />
        <span>{t(s.label)}</span>
      </button>
    {/each}
  </nav>

  <div class="body" role="region" aria-label={t(SECTIONS.find((s) => s.id === section)?.label ?? "settings.section.general")}>
    {#if section === "general"}
      <General {...ctx} />
    {:else if section === "hotkeys"}
      <Hotkeys {...ctx} />
    {:else if section === "ingame"}
      <InGame {...ctx} />
    {:else if section === "privacy"}
      <Privacy {...ctx} />
    {:else if section === "assistant"}
      <Assistant {...ctx} />
    {:else}
      <About />
    {/if}
  </div>

  {#if error}<p class="error" role="alert">{error}</p>{/if}
  <p class="saves"><LucideIcon name="check" size={18} />{t("settings.savesNow")}</p>
</section>

<style>
  .settings {
    margin-bottom: var(--gap-2);
    font-size: var(--fs-body);
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
    white-space: nowrap;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: var(--gap-2);
    margin: 0 0 var(--gap-3);
  }
  .tile {
    flex-direction: column;
    gap: var(--gap-1);
    min-height: 72px;
    min-width: 0;
    padding: var(--gap-2) var(--gap-1);
    font-family: var(--font-ui);
    font-size: var(--fs-body);
    font-weight: 400;
    letter-spacing: 0;
    color: var(--text-2);
    background: linear-gradient(180deg, var(--surface-2), var(--surface));
    border: 1px solid var(--line-strong);
    border-radius: var(--card-radius);
  }
  /* A long label (ru "Горячие клавиши") wraps to a second line instead of being cut (B14). */
  .tile span {
    max-width: 100%;
    text-align: center;
    line-height: 1.2;
    overflow-wrap: break-word;
  }
  .tile[aria-current="page"] {
    color: var(--primary-strong);
    background: linear-gradient(180deg, var(--gold-glow), var(--surface));
    border-color: var(--primary);
  }
  .error {
    font-size: var(--fs-body);
  }
  .saves {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    margin: var(--gap-4) 0 0;
    font-size: var(--fs-secondary);
    color: var(--good);
  }
</style>
