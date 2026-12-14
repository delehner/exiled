<script lang="ts">
  // The one-click telemetry consent (change one-click-consent). Shown on the first run, and
  // whenever the shipped terms changed (state `needs_consent`), over the overlay's content.
  // Telemetry stays off until the player clicks: "Accept all" accepts every kind of data of the
  // current terms version at once (recorded with that version, `accept_telemetry_terms`);
  // "Choose" opens one switch per kind on this screen, all off, and "Save choices" records
  // exactly those; "Not now" leaves everything off. No pre-checked choice, nothing sent before
  // the click, and each kind stays revocable in Ajustes › Privacidade.
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { i18n, t, type MessageKey } from "./i18n/index.svelte";
  import type { TelemetryStatus } from "./types";
  import type { TelemetryDataType } from "./domain";
  import type { LucideName } from "./ui/lucide";
  import LucideIcon from "./ui/LucideIcon.svelte";
  import Toggle from "./settings/Toggle.svelte";
  import { consentWanted, markConsentAsked, readConsentAsked } from "./consent";
  import { modal } from "./focusTrap";

  const KINDS: Record<TelemetryDataType, { title: MessageKey; text: MessageKey; icon: LucideName }> = {
    crafting_outcomes: { title: "terms.craft.title", text: "consent.kind.craft", icon: "hammer" },
    app_usage: { title: "terms.usage.title", text: "consent.kind.usage", icon: "mouse-pointer-2" },
    gameplay: { title: "terms.gameplay.title", text: "consent.kind.gameplay", icon: "gamepad-2" },
  };

  let status = $state<TelemetryStatus | null>(null);
  let asked = $state(readConsentAsked());
  let busy = $state(false);
  let error = $state<string | null>(null);
  let chooseOpen = $state(false);
  // Every switch starts off (no pre-checked box, LGPD/GDPR).
  let chosen = $state<TelemetryDataType[]>([]);

  $effect(() => {
    const unlisten = listen<TelemetryStatus>("telemetry-status", (e) => (status = e.payload));
    invoke<TelemetryStatus>("get_telemetry")
      .then((s) => (status = s))
      .catch((e) => console.warn("could not read the telemetry status", e));
    return () => {
      unlisten.then((f) => f());
    };
  });

  const shown = $derived(consentWanted(status?.state ?? null, asked));

  function done() {
    asked = true;
    markConsentAsked();
  }

  function toggle(kind: TelemetryDataType, on: boolean) {
    chosen = on ? [...chosen.filter((k) => k !== kind), kind] : chosen.filter((k) => k !== kind);
  }

  async function accept(dataTypes: TelemetryDataType[]) {
    if (!status || busy || dataTypes.length === 0) return;
    busy = true;
    error = null;
    try {
      status = await invoke<TelemetryStatus>("accept_telemetry_terms", { version: status.terms_version, dataTypes });
      done();
    } catch (e: unknown) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      busy = false;
    }
  }

  async function notNow() {
    if (busy) return;
    // Terms that changed under an old consent: it is cleared, so nothing is ever sent under it.
    if (status?.state === "needs_consent") {
      busy = true;
      try {
        status = await invoke<TelemetryStatus>("turn_off_telemetry");
      } catch (e: unknown) {
        error = e instanceof Error ? e.message : String(e);
        busy = false;
        return;
      }
      busy = false;
    }
    done();
  }

  // Keyboard focus starts in the dialog, not on the overlay under the scrim.
  const focusFirst = (node: HTMLElement) => {
    node.focus();
  };
  const openPage = (page: "privacy" | "terms") =>
    invoke("open_legal_page", { page, locale: i18n.locale }).catch((e) => console.warn("could not open the page", e));
</script>

{#if shown && status}
  <!-- A modal: the overlay behind is inert and Tab stays in the sheet until the player answers. -->
  <div class="scrim" data-testid="consent-screen" use:modal>
    <div class="x-card sheet" role="dialog" aria-modal="true" tabindex="-1" use:focusFirst aria-labelledby="consent-title" aria-describedby="consent-lead consent-notice">
      <h2 id="consent-title" class="x-title"><LucideIcon name="shield-check" size={24} />{t("consent.title")}</h2>
      <p id="consent-lead" class="lead">{t("consent.lead")}</p>
      <p id="consent-notice" class="notice"><LucideIcon name="eye-off" size={20} /><span>{t("consent.notice")}</span></p>

      <button type="button" class="x-btn" disabled={busy} onclick={() => accept([...status!.offered_data_types])}>
        <LucideIcon name="check" size={20} />{t("consent.accept")}
      </button>
      <div class="more">
        <button type="button" class="x-chip tap" disabled={busy} aria-expanded={chooseOpen} aria-controls="consent-kinds" onclick={() => (chooseOpen = !chooseOpen)}>
          <LucideIcon name="sliders-horizontal" size={18} />{t("consent.choose")}<span class="chev" class:open={chooseOpen}><LucideIcon name="chevron-down" size={16} /></span>
        </button>
        <button type="button" class="x-chip tap" disabled={busy} onclick={notNow}><LucideIcon name="x" size={18} />{t("consent.notNow")}</button>
      </div>

      {#if chooseOpen}
        <div id="consent-kinds" class="choose">
          <ul class="kinds" aria-label={t("consent.choose")}>
            {#each status.offered_data_types as kind (kind)}
              <li>
                <span class="ico"><LucideIcon name={KINDS[kind].icon} size={22} /></span>
                <label class="lbl" for="consent-{kind}">
                  <span class="kt">{t(KINDS[kind].title)}</span>
                  <span class="ks">{t(KINDS[kind].text)}</span>
                </label>
                <Toggle id="consent-{kind}" checked={chosen.includes(kind)} disabled={busy} onchange={(on) => toggle(kind, on)} />
              </li>
            {/each}
          </ul>
          {#if chosen.length === 0}<p class="x-sec pick" id="consent-pick">{t("consent.pickOne")}</p>{/if}
          <button
            type="button"
            class="x-chip tap save"
            disabled={busy || chosen.length === 0}
            aria-describedby={chosen.length === 0 ? "consent-pick" : undefined}
            onclick={() => accept([...chosen])}
          >
            <LucideIcon name="save" size={18} />{t("consent.save")}
          </button>
        </div>
      {/if}

      <p class="legal">
        <button type="button" class="link" onclick={() => openPage("terms")}>{t("consent.terms")}<LucideIcon name="external-link" size={14} /></button>
        <button type="button" class="link" onclick={() => openPage("privacy")}>{t("consent.privacy")}<LucideIcon name="external-link" size={14} /></button>
        <span class="x-sec">{t("consent.version", { version: status.terms_version })}</span>
      </p>
      {#if error}<p class="warn" role="alert">{error}</p>{/if}
    </div>
  </div>
{/if}

<style>
  .scrim {
    position: absolute;
    inset: 0;
    z-index: 5;
    display: grid;
    place-items: center;
    padding: var(--gap-3);
    overflow-y: auto;
    background: color-mix(in srgb, var(--bg-solid) 82%, transparent);
  }
  .sheet:focus {
    outline: none;
  }
  .sheet {
    display: grid;
    gap: var(--gap-3);
    width: 100%;
    max-width: 440px;
    margin: auto 0;
    font-size: var(--fs-body);
    color: var(--text);
  }
  h2 {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    margin: 0;
  }
  h2 :global(svg),
  .notice :global(svg),
  .ico {
    flex: none;
    color: var(--primary-strong);
  }
  .lead {
    margin: 0;
    color: var(--text-2);
  }
  .notice {
    display: flex;
    align-items: flex-start;
    gap: var(--gap-2);
    margin: 0;
  }
  .notice :global(svg) {
    margin-top: 2px;
  }
  /* Choose and Not now: real bordered buttons at body size, side by side, never hidden. */
  .more {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: var(--gap-2);
  }
  .more .x-chip,
  .save {
    justify-content: center;
    min-height: var(--tap);
    font-size: var(--fs-body);
    color: var(--text);
  }
  .chev {
    display: inline-flex;
    transition: transform 0.15s;
  }
  .chev.open {
    transform: rotate(180deg);
  }
  .choose {
    display: grid;
    gap: var(--gap-2);
  }
  .kinds {
    display: grid;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .kinds li {
    display: grid;
    grid-template-columns: auto 1fr auto;
    align-items: center;
    gap: var(--gap-2) var(--gap-3);
    padding: var(--gap-2) 0;
    border-top: 1px solid var(--line);
  }
  .kinds li:last-child {
    border-bottom: 1px solid var(--line);
  }
  .lbl {
    display: grid;
    gap: 2px;
    cursor: pointer;
  }
  .kt {
    font-weight: 600;
  }
  .ks {
    color: var(--text-2);
  }
  .pick {
    margin: 0;
  }
  .legal {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: var(--gap-1) var(--gap-4);
    margin: 0;
  }
  .link {
    display: inline-flex;
    align-items: center;
    gap: var(--gap-1);
    min-height: var(--tap);
    padding: 0 var(--gap-2);
    font: inherit;
    font-size: var(--fs-secondary);
    color: var(--text-2);
    background: none;
    border: 0;
    text-decoration: underline;
    text-underline-offset: 3px;
    cursor: pointer;
  }
  .link:hover {
    color: var(--text);
  }
  .link:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 2px;
  }
  .legal .x-sec {
    font-size: var(--fs-secondary);
  }
  .warn {
    margin: 0;
    color: var(--amber);
  }
</style>
