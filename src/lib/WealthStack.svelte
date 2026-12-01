<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { formatNumber, t } from "./i18n/index.svelte";
  import { gameName } from "./i18n/gameNames.svelte";
  import InfoTip from "./InfoTip.svelte";
  import type { Settings, StackApplied, WealthTarget } from "./types";

  // "Update in Wealth": the copied item is a stack of a currency, and Wealth keeps how many
  // of each currency the player holds. One click sets (or adds) the stack to that count and
  // remembers when, with an undo. The stash cannot be read (no memory or screen reading, and
  // GGG's account API needs an approved app), so this is how the count follows what the
  // player copies anyway. Nothing is sent to the game and no price is needed.
  let {
    item,
    settings,
    clickThrough,
    onsettings,
  }: {
    /** The checked item's identity, so the target is read again for each new check. */
    item: unknown;
    settings: Settings;
    clickThrough: boolean;
    onsettings: (s: Settings) => void;
  } = $props();

  let target = $state<WealthTarget | null>(null);
  let applied = $state<StackApplied | null>(null);
  let error = $state<string | null>(null);
  let busy = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;

  $effect(() => {
    void item;
    let stale = false;
    target = null;
    applied = null;
    invoke<WealthTarget | null>("get_wealth_target")
      .then((v) => {
        if (stale) return;
        target = v;
        // A toast that arrived before the target was read may belong to an older check.
        if (v && applied && applied.check_id !== v.check_id) applied = null;
      })
      .catch((e) => console.warn("could not read the Wealth target", e));
    return () => (stale = true);
  });

  // The press itself updated Wealth ("update Wealth on the hotkey" is on).
  $effect(() => {
    const un = listen<StackApplied>("wealth-updated", (e) => show(e.payload));
    return () => {
      un.then((f) => f());
    };
  });

  function show(a: StackApplied) {
    // The press of an older check must not show on the item in view now.
    if (target && a.check_id !== target.check_id) return;
    applied = a;
    error = null;
    if (target) target = { ...target, held: a.now };
    clearTimeout(timer);
    timer = setTimeout(() => (applied = null), 12000);
  }

  async function update() {
    if (busy || clickThrough) return;
    busy = true;
    error = null;
    try {
      show(await invoke<StackApplied>("wealth_apply_stack", { add: settings.wealth_add_stacks }));
    } catch (e) {
      error = typeof e === "string" ? e : String(e);
    } finally {
      busy = false;
    }
  }

  async function undo() {
    const a = applied;
    if (!a || busy) return;
    busy = true;
    try {
      await invoke("wealth_undo_stack", { id: a.id });
      if (target) target = { ...target, held: a.previous };
      applied = null;
    } catch (e) {
      error = typeof e === "string" ? e : String(e);
    } finally {
      busy = false;
    }
  }

  async function setMode(add: boolean) {
    if (settings.wealth_add_stacks === add) return;
    try {
      onsettings(await invoke<Settings>("set_settings", { settings: { ...settings, wealth_add_stacks: add } }));
    } catch (e) {
      error = typeof e === "string" ? e : String(e);
    }
  }

  const n = (v: number) => formatNumber(v);
</script>

{#if target}
  <section class="wealth" aria-label={t("hub.wealth.title")}>
    <div class="head">
      <strong>{t("hub.wealth.title")}</strong>
      <InfoTip label={t("hub.wealth.why")}><p>{t("hub.wealth.explain")}</p></InfoTip>
    </div>
    <p class="line">
      {t("hub.wealth.stack", { stack: n(target.stack), currency: gameName(target.currency) })}
      {#if target.held}· {t("hub.wealth.held", { count: n(target.held.count) })}{/if}
    </p>
    <div class="mode" role="group" aria-label={t("hub.wealth.mode")}>
      <button class="text" aria-pressed={!settings.wealth_add_stacks} onclick={() => setMode(false)}>{t("hub.wealth.replace")}</button>
      <button class="text" aria-pressed={settings.wealth_add_stacks} onclick={() => setMode(true)}>{t("hub.wealth.add")}</button>
    </div>
    <button class="primary" disabled={busy || clickThrough} onclick={update}>{t("hub.wealth.update")}</button>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </section>
{/if}

{#if applied}
  <div class="toast" role="status">
    <span
      >{t(applied.add ? "hub.wealth.done.add" : "hub.wealth.done.set", {
        currency: gameName(applied.currency),
        count: n(applied.now.count),
      })}</span
    >
    <button class="link" onclick={undo} disabled={busy}>{t("hub.wealth.undo")}</button>
  </div>
{/if}

<style>
  .wealth {
    display: grid;
    gap: var(--space-2);
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface-sunken);
    font-size: var(--fs-sm);
  }
  .head {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .line {
    margin: 0;
    color: var(--text-2);
  }
  .mode {
    display: flex;
    gap: var(--space-2);
  }
  .error {
    margin: 0;
    color: var(--danger);
    font-size: var(--fs-xs);
  }
  .toast {
    position: sticky;
    bottom: var(--space-2);
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-3);
    margin-top: var(--space-2);
    padding: var(--space-2) var(--space-3);
    background: var(--surface);
    border: 1px solid var(--success);
    border-radius: var(--radius);
    font-size: var(--fs-sm);
  }
</style>
