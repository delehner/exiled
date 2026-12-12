<script lang="ts">
  // Ajustes › Geral (change overlay-ia-personagem-hub, chunk C): Liga first, then Idioma, Idioma
  // do jogo, Moeda, Texto, Escala, Abrir com o Windows and Log do jogo (what it reads stays on
  // screen); "Restaurar padrões" at the end.
  import { invoke } from "@tauri-apps/api/core";
  import { detectLocale, LOCALE_NAMES, LOCALES, setLocale, t } from "../i18n/index.svelte";
  import Rich from "../i18n/Rich.svelte";
  import { GAME_LANGUAGE_NAMES } from "../i18n/names";
  import { GAME_LANGUAGES, TEXT_SIZES, UI_SCALES, type ClientLanguage, type LeagueInfo, type LeagueList } from "../types";
  import { isHardcoreLeague } from "../leagues";
  import { loadMoney, short, unitNames } from "../moneyStore.svelte";
  import LucideIcon from "../ui/LucideIcon.svelte";
  import Row from "./Row.svelte";
  import Toggle from "./Toggle.svelte";
  import { RESET_KEYS, type SectionProps } from "./sections";

  let { settings, loaded, save, restore }: SectionProps = $props();

  let leagues = $state<LeagueInfo[]>([]);
  /** The league set here until the trade site stopped listing it (it ended). */
  let endedLeague = $state<string | null>(null);
  let leagueInput = $state("");
  let logPathInput = $state("");

  // Suggestions only: without them (poe2scout down) the field still takes any name.
  $effect(() => {
    invoke<LeagueList>("get_leagues")
      .then((l) => {
        leagues = l.leagues;
        endedLeague = l.ended;
      })
      .catch(() => (leagues = []));
  });

  $effect(() => {
    loadMoney();
  });

  $effect(() => {
    logPathInput = settings.log_path ?? "";
  });

  const currentLeague = $derived(leagues.find((l) => l.current)?.name ?? null);

  /** The picker's "Other…" entry: shows the field where any league name can be typed. */
  const OTHER_LEAGUE = "\u0000other";
  let typingLeague = $state(false);

  /** Every listed league, plus the one set when no source lists it (typed by hand). */
  const leagueChoices = $derived.by(() => {
    const names = leagues.map((l) => l.name);
    const set = settings.league;
    return set && !names.some((n) => n.toLowerCase() === set.toLowerCase()) ? [set, ...names] : names;
  });

  const leagueSelected = $derived.by(() => {
    if (typingLeague) return OTHER_LEAGUE;
    const set = settings.league;
    if (!set) return "";
    return leagueChoices.find((n) => n.toLowerCase() === set.toLowerCase()) ?? set;
  });

  function onLeaguePick(e: Event & { currentTarget: HTMLSelectElement }) {
    const value = e.currentTarget.value;
    if (value === OTHER_LEAGUE) {
      leagueInput = settings.league ?? "";
      typingLeague = true;
      return;
    }
    typingLeague = false;
    const next = value === "" ? null : value;
    if (next !== settings.league) save({ ...settings, league: next });
  }

  async function onLeague() {
    const name = leagueInput.trim();
    const next = name === "" ? null : name;
    if (next !== settings.league && !(await save({ ...settings, league: next }))) return;
    typingLeague = false;
  }

  function onUiLanguage(e: Event & { currentTarget: HTMLSelectElement }) {
    const value = e.currentTarget.value;
    const next = value === "" ? null : value;
    // Shown at once; saved with the rest (App and the launcher read it on load and on save).
    setLocale(next);
    save({ ...settings, ui_language: next });
  }

  const unitChoices = $derived.by(() => {
    const list = unitNames();
    const current = settings.currency_units.default_unit;
    return list.includes(current) ? list : [current, ...list];
  });

  function onDefaultUnit(e: Event & { currentTarget: HTMLSelectElement }) {
    const unit = e.currentTarget.value;
    if (unit !== settings.currency_units.default_unit) save({ ...settings, currency_units: { ...settings.currency_units, default_unit: unit } });
  }

  function onLogPath() {
    const path = logPathInput.trim();
    const next = path === "" ? null : path;
    if (next !== settings.log_path) save({ ...settings, log_path: next });
  }
</script>

<Row icon="flag" label={t("settings.league")} labelFor="set-league">
  {#snippet more()}{t("settings.league.note")}{/snippet}
  <select id="set-league" value={leagueSelected} disabled={!loaded} onchange={onLeaguePick}>
    <option value="">{currentLeague ? t("settings.league.current", { league: currentLeague }) : t("settings.league.currentUnknown")}</option>
    {#each leagueChoices as name (name)}<option value={name}>{name}</option>{/each}
    <option value={OTHER_LEAGUE}>{t("settings.league.other")}</option>
  </select>
</Row>
{#if typingLeague}
  <Row label={t("settings.league.other")} labelFor="set-league-other" sub>
    <input id="set-league-other" type="text" bind:value={leagueInput} disabled={!loaded} onchange={onLeague} spellcheck="false" />
  </Row>
{/if}
{#if !settings.league && endedLeague && currentLeague}
  <p class="warn" role="status">{t("settings.league.ended", { ended: endedLeague, league: currentLeague })}</p>
{/if}
{#if !settings.league && currentLeague && isHardcoreLeague(currentLeague)}
  <!-- Never a silent hardcore fallback: only hardcore leagues are listed (no Standard). -->
  <p class="warn" role="status">{t("settings.league.hardcore", { league: currentLeague })}</p>
{/if}

<Row icon="languages" label={t("settings.language")} labelFor="set-lang">
  {#snippet more()}{t("settings.language.note")}{/snippet}
  <select id="set-lang" value={settings.ui_language ?? ""} disabled={!loaded} onchange={onUiLanguage}>
    <option value="">{t("settings.language.system", { language: LOCALE_NAMES[detectLocale()] })}</option>
    {#each LOCALES as code (code)}<option value={code} lang={code}>{LOCALE_NAMES[code]}</option>{/each}
  </select>
</Row>

<Row icon="globe" label={t("settings.gameLanguage")} labelFor="set-game-lang">
  {#snippet more()}{t("settings.gameLanguage.note")}{/snippet}
  <select
    id="set-game-lang"
    value={settings.game_language ?? ""}
    disabled={!loaded}
    onchange={(e) => save({ ...settings, game_language: e.currentTarget.value === "" ? null : (e.currentTarget.value as ClientLanguage) })}
  >
    <option value="">{t("settings.gameLanguage.auto")}</option>
    {#each GAME_LANGUAGES as code (code)}<option value={code} lang={code}>{GAME_LANGUAGE_NAMES[code]}</option>{/each}
  </select>
</Row>

<Row icon="coins" label={t("settings.currency")} labelFor="set-unit">
  {#snippet more()}{t("settings.currency.note")}{/snippet}
  <select id="set-unit" value={settings.currency_units.default_unit} disabled={!loaded} onchange={onDefaultUnit}>
    {#each unitChoices as name (name)}<option value={name}>{short(name) === name ? name : `${name} (${short(name)})`}</option>{/each}
  </select>
</Row>

<Row icon="type" label={t("settings.textSize")} labelFor="set-text">
  {#snippet more()}{t("settings.textSize.note")}{/snippet}
  <select id="set-text" value={settings.text_size_pct} disabled={!loaded} onchange={(e) => save({ ...settings, text_size_pct: Number(e.currentTarget.value) })}>
    {#each TEXT_SIZES as pct (pct)}<option value={pct}>{pct}%</option>{/each}
  </select>
</Row>

<Row icon="search" label={t("settings.scale")} labelFor="set-scale">
  {#snippet more()}{t("settings.scale.note")}{/snippet}
  <select id="set-scale" value={settings.ui_scale_pct} disabled={!loaded} onchange={(e) => save({ ...settings, ui_scale_pct: Number(e.currentTarget.value) })}>
    {#each UI_SCALES as pct (pct)}<option value={pct}>{pct}%</option>{/each}
  </select>
</Row>

<Row icon="power" label={t("settings.startWithWindows")} labelFor="set-start">
  {#snippet more()}{t("settings.startWithWindows.note")}{/snippet}
  <Toggle id="set-start" checked={settings.start_with_windows} disabled={!loaded} onchange={(on) => save({ ...settings, start_with_windows: on })} />
</Row>

<Row icon="file-text" label={t("settings.log")} labelFor="set-log" note={t("settings.log.short")} noteId="log-note">
  {#snippet more()}{t("settings.log.note")}{/snippet}
  {#if settings.log_enabled}<span class="x-badge good"><LucideIcon name="check" size={16} />{t("settings.tag.local")}</span>{/if}
  <Toggle id="set-log" checked={settings.log_enabled} disabled={!loaded} describedby="log-note" onchange={(on) => save({ ...settings, log_enabled: on })} />
</Row>
{#if settings.log_enabled}
  <Row label={t("settings.logPath")} labelFor="set-log-path" sub>
    {#snippet more()}<Rich text={t("settings.logPath.note")}>{#snippet path()}<code>logs\Client.txt</code>{/snippet}</Rich>{/snippet}
    <input id="set-log-path" type="text" bind:value={logPathInput} disabled={!loaded} onchange={onLogPath} placeholder={t("settings.logPath.auto")} spellcheck="false" />
  </Row>
{/if}

<button type="button" class="x-chip reset" disabled={!loaded} onclick={() => restore(RESET_KEYS.general ?? [])}>
  <LucideIcon name="undo-2" size={18} />{t("settings.hotkeys.reset")}
</button>

<style>
  .warn {
    margin: var(--gap-1) 0 var(--gap-2);
    font-size: var(--fs-body);
    color: var(--amber);
  }
  .reset {
    min-height: var(--tap);
    margin-top: var(--gap-4);
  }
  code {
    color: var(--accent);
  }
</style>
