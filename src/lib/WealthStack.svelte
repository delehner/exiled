<script lang="ts">
  import { saveSettings } from "./settingsSave";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { formatNumber, t } from "./i18n/index.svelte";
  import { gameName } from "./i18n/gameNames.svelte";
  import { commandErrorText } from "./i18n/errors";
  import Hint from "./Hint.svelte";
  import IconAction from "./ui/IconAction.svelte";
  import Row from "./ui/Row.svelte";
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
      error = commandErrorText(e);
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
      error = commandErrorText(e);
    } finally {
      busy = false;
    }
  }

  async function setMode(add: boolean) {
    if (settings.wealth_add_stacks === add) return;
    try {
      const saved = await saveSettings(settings, { ...settings, wealth_add_stacks: add });
      // A newer save started meanwhile: its answer is the one shown (the latest wins).
      if (saved !== null) onsettings(saved);
    } catch (e) {
      error = commandErrorText(e);
    }
  }

  const n = (v: number) => formatNumber(v);
</script>

{#if target}
  <section class="wealth" aria-label={t("hub.wealth.title")}>
    <Row icon="wealth" title={t("hub.wealth.stack", { stack: n(target.stack), currency: gameName(target.currency) })} detail={target.held ? t("hub.wealth.held", { count: n(target.held.count) }) : undefined}>
      {#snippet actions()}
        <span class="mode" role="group" aria-label={t("hub.wealth.mode")}>
          <IconAction icon="equals" pressed={!settings.wealth_add_stacks} label={t("hub.wealth.replace")} onclick={() => setMode(false)} />
          <IconAction icon="plus" pressed={settings.wealth_add_stacks} label={t("hub.wealth.add")} onclick={() => setMode(true)} />
        </span>
        <IconAction icon="check" tone="ok" label={t("hub.wealth.update")} disabled={busy || clickThrough} onclick={update} />
        <Hint name={t("hub.wealth.why")}><p>{t("hub.wealth.explain")}</p></Hint>
      {/snippet}
    </Row>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </section>
{/if}

{#if applied}
  <div class="toast" role="status">
    <Row
      tone="ok"
      icon="check"
      title={t(applied.add ? "hub.wealth.done.add" : "hub.wealth.done.set", {
        currency: gameName(applied.currency),
        count: n(applied.now.count),
      })}
    >
      {#snippet actions()}<IconAction icon="undo" label={t("hub.wealth.undo")} onclick={undo} disabled={busy} />{/snippet}
    </Row>
  </div>
{/if}

<style>
  .wealth {
    display: grid;
    gap: 4px;
  }
  .mode {
    display: flex;
    gap: 2px;
  }
  .error {
    margin: 0;
    color: var(--danger);
    font-size: var(--fs-secondary);
  }
  .toast {
    position: sticky;
    bottom: var(--space-2);
    margin-top: var(--space-2);
  }
</style>
