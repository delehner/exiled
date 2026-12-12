<script lang="ts">
  // Guided gear capture: the game cannot be read, so the player hovers each slot of the
  // character panel and presses the price-check hotkey (the same single Ctrl+C as always);
  // while this walk runs, the item goes to the slot asked for instead of the item view. The
  // panel says what the app cannot do: it does not notice the character panel opening or
  // changing, so what it shows is only as fresh as the capture.
  import { invoke } from "@tauri-apps/api/core";
  import { track, type UsageEvent } from "./telemetry";
  import { t } from "./i18n/index.svelte";
  import Rich from "./i18n/Rich.svelte";
  import { slotName } from "./i18n/names";
  import { currentHotkeys } from "./hotkeys.svelte";
  import { CLASS_SUGGESTIONS } from "./classes";
  import { gear, listenGear, activeCharacter, ageDays } from "./gear.svelte";
  import ConfirmAction from "./ui/ConfirmAction.svelte";
  import SlotGrid, { type SlotCell } from "./SlotGrid.svelte";
  import Hint from "./Hint.svelte";
  import Chip from "./ui/Chip.svelte";
  import IconAction from "./ui/IconAction.svelte";
  import type { StepState } from "./types";

  let { clickThrough, onimporttree }: { clickThrough: boolean; onimporttree: () => void } = $props();

  const info = $derived(gear.info);
  const session = $derived(info?.session ?? null);
  const active = $derived(activeCharacter(info));
  let error = $state<string | null>(null);
  let asking = $state(false);
  let chosen = $state("");
  let newName = $state("");
  let newClass = $state("");

  $effect(() => {
    listenGear();
  });

  // While the capture is on screen, tell the backend so: a capture whose panel is gone (another view,
  // the overlay hidden) must not keep taking the hotkey away from the item view.
  $effect(() => {
    if (!session) return;
    const beat = setInterval(() => invoke("capture_heartbeat").catch(() => {}), 1500);
    invoke("capture_heartbeat").catch(() => {});
    return () => clearInterval(beat);
  });

  const STATE_KEY: Record<StepState, "gear.state.pending" | "gear.state.current" | "gear.state.captured" | "gear.state.skipped" | "gear.state.empty"> = {
    empty: "gear.state.empty",
    pending: "gear.state.pending",
    current: "gear.state.current",
    captured: "gear.state.captured",
    skipped: "gear.state.skipped",
  };

  // Capture steps for usage telemetry (the step only, never the slot or the item).
  const STEPS: Record<string, Extract<UsageEvent, { type: "capture_step" }>["step"]> = {
    capture_confirm: "slot_captured",
    capture_skip: "skipped",
    capture_redo: "redone",
    capture_finish: "finished",
    capture_cancel: "cancelled",
  };

  async function call(cmd: string, args?: Record<string, unknown>) {
    error = null;
    try {
      await invoke(cmd, args);
      const step = STEPS[cmd];
      if (step) track({ type: "capture_step", step });
    } catch (e) {
      error = String(e);
    }
  }

  async function start(who?: { name: string; class: string }) {
    error = null;
    try {
      await invoke("capture_start", { name: who?.name ?? null, class: who?.class ?? null, slot: null });
      track({ type: "capture_step", step: "started" });
      asking = false;
    } catch (e) {
      if (String(e) === "unknown_character") {
        openAsking();
      } else {
        error = t("gear.error", { message: String(e) });
      }
    }
  }

  function openAsking() {
    asking = true;
    const first = info?.characters[0];
    chosen = info?.active ?? first?.name ?? "";
    newName = "";
    newClass = info?.log_class ?? "";
  }

  function begin() {
    const log = info?.log_character;
    if (log) void start(log);
    else openAsking();
  }

  function submitWho() {
    const saved = info?.characters.find((c) => c.name === chosen);
    if (chosen && saved) void start({ name: saved.name, class: saved.class });
    else if (newName.trim() && newClass.trim()) void start({ name: newName.trim(), class: newClass.trim() });
  }

  const canStart = $derived(
    (!!chosen && !!info?.characters.some((c) => c.name === chosen)) || (!!newName.trim() && !!newClass.trim()),
  );

  const cells = $derived<SlotCell[]>(
    (session?.steps ?? []).map((s) => ({
      slot: s.slot,
      item: s.item,
      icon: null,
      rarity: s.rarity,
      need: "unknown" as const,
      capture: s.state,
      note: s.state === "captured" && s.item ? `✓ ${s.item}` : t(STATE_KEY[s.state]),
    })),
  );
  const done = $derived(session ? session.steps.filter((s) => s.state === "captured" || s.state === "skipped").length : 0);
  const anyCaptured = $derived(session?.steps.some((s) => s.state === "captured" || s.state === "skipped") ?? false);

  function when(at: number): string {
    const days = ageDays(info?.now ?? at, at);
    return days === 0 ? t("gear.today") : t("gear.ago", { count: days });
  }
  const newest = $derived(active?.slots.length ? Math.max(...active.slots.map((s) => s.captured_at)) : null);
  const oldest = $derived(active?.slots.length ? Math.min(...active.slots.map((s) => s.captured_at)) : null);
</script>

<section class="gear" aria-labelledby="gear-title">
  <div class="head">
    <h3 id="gear-title">{t("gear.title")}</h3>
    {#if !session && !asking}<Hint name={t("gear.tipLabel")}><p>{t("gear.notDetected")}</p></Hint>{/if}
    {#if active && !session && !asking}
      <ConfirmAction class="forget" label={t("gear.forget")} testid="forget-character" onconfirm={() => call("forget_character", { name: active.name })} />
    {/if}
  </div>

  {#if session}
    <div class="walk" role="group" aria-label={t("gear.panelLabel")}>
      {#if session.current}
        <p class="step" role="status">
          <b>{slotName(session.current)}</b> · {t("gear.line", { done: Math.min(done + 1, session.steps.length), total: session.steps.length })}
          {#if currentHotkeys.price_check}<kbd>{currentHotkeys.price_check}</kbd>{/if}
          <Hint name={t("gear.tipLabel")}>
            <p>{t("gear.character", { name: session.character.name, class: session.character.class })}</p>
            <p>{t("gear.noHotkey", { slot: slotName(session.current) })}</p>
            <p>{t("gear.notDetectedShort")}</p>
            {#if !session.single}<p>{t("gear.hintClick")}</p>{/if}
          </Hint>
        </p>
      {:else}
        <p class="step" role="status">{t("gear.doneTitle")}</p>
      {/if}

      {#if session.mismatch}
        <div class="alert" role="alert">
          <p>{t("gear.mismatch", { item: session.mismatch.item, class: session.mismatch.item_class ?? "?", slot: slotName(session.mismatch.slot) })}</p>
          <div class="row">
            <IconAction icon="check" tone="ok" label={t("gear.mismatchKeep")} onclick={() => call("capture_confirm")} />
            <IconAction icon="refresh" label={t("gear.mismatchRetry")} onclick={() => call("capture_reject")} />
          </div>
        </div>
      {:else if gear.notice}
        <p class="row" role="status">
          <Chip tone="warn" glyph="!" caps={false}>{gear.notice === "not_game" ? t("f2.notGame") : gear.notice === "not_item" ? t("gear.notItem") : gear.notice === "retry" ? t("gear.retry") : gear.notice === "not_equipped" ? t("gear.notEquipped") : gear.notice === "uncalibrated" ? t("gear.uncalibrated") : t("gear.finishedHint")}</Chip>
        </p>
      {/if}

      <SlotGrid {cells} selected={session.current} onselect={(slot) => call("capture_redo", { slot })} />

      <div class="row bar">
        {#if session.done}
          <button class="primary" onclick={() => call("capture_finish", { early: false })}>{t("gear.save")}</button>
        {/if}
        <span class="acts">
          <IconAction icon="back" label={t("gear.back")} onclick={() => call("capture_back")} disabled={!anyCaptured} />
          {#if session.current}
            <IconAction icon="skip" label={t("gear.skip")} onclick={() => call("capture_skip")} />
            <IconAction icon="empty" label={t("gear.empty")} onclick={() => call("capture_empty")} />
          {/if}
          {#if !session.done && anyCaptured && !session.single}
            <IconAction icon="save" tone="ok" label={t("gear.saveSoFar")} onclick={() => call("capture_finish", { early: true })} />
          {/if}
          <IconAction icon="close" tone="danger" label={t("gear.cancel")} onclick={() => call("capture_cancel")} />
        </span>
      </div>
      {#if session.done && !session.single && !info?.has_code}
        <div class="tree">
          <h4 class="head">{t("gear.treeTitle")} <Hint name={t("gear.treeTitle")}><p>{t("gear.treeBody")}</p></Hint></h4>
          <span><IconAction icon="tree" label={t("gear.treeImport")} onclick={onimporttree} disabled={clickThrough} /></span>
        </div>
      {/if}
    </div>
  {:else if asking}
    <form
      class="ask"
      onsubmit={(e) => {
        e.preventDefault();
        submitWho();
      }}
    >
      <h4 class="head">{t("gear.who.title")} <Hint name={t("gear.who.title")}><p>{t("gear.who.help")}</p></Hint></h4>
      {#if info?.characters.length}
        <label for="gear-saved">{t("gear.who.saved")}</label>
        <select id="gear-saved" bind:value={chosen}>
          {#each info.characters as c (c.name)}
            <option value={c.name}>{t("gear.character", { name: c.name, class: c.class })}</option>
          {/each}
          <option value="">{t("gear.who.new")}</option>
        </select>
      {/if}
      {#if !chosen}
        <label for="gear-name">{t("gear.who.name")}</label>
        <input id="gear-name" type="text" bind:value={newName} maxlength="40" autocomplete="off" spellcheck="false" />
        <label for="gear-class">{t("gear.who.class")}</label>
        <input id="gear-class" type="text" list="gear-classes" bind:value={newClass} maxlength="40" autocomplete="off" />
        <datalist id="gear-classes">{#each CLASS_SUGGESTIONS as c}<option value={c}></option>{/each}</datalist>
      {/if}
      <div class="row">
        <button class="primary" type="submit" disabled={!canStart || clickThrough}>{t("gear.who.start")}</button>
        <IconAction icon="close" label={t("gear.cancel")} onclick={() => (asking = false)} />
      </div>
    </form>
  {:else}
    {#if active}
      <div class="row who">
        {#if info && info.characters.length > 1}
          <select id="gear-active" aria-label={t("gear.active")} value={info.active ?? ""} onchange={(e) => call("set_active_character", { name: e.currentTarget.value || null })}>
            {#each info.characters as c (c.name)}
              <option value={c.name}>{t("gear.character", { name: c.name, class: c.class })}</option>
            {/each}
          </select>
        {:else}
          <strong>{t("gear.character", { name: active.name, class: active.class })}</strong>
        {/if}
        {#if newest !== null && oldest !== null}
          <Chip tone="neutral">{t("gear.captured", { when: when(newest) })}</Chip>
          {#if oldest !== newest}<Chip tone="warn" glyph="!">{t("gear.oldest", { when: when(oldest) })}</Chip>{/if}
        {/if}
      </div>
    {:else}
      <p class="muted">{t("gear.none")}</p>
    {/if}
    <div class="row">
      <button class="primary" onclick={begin} disabled={clickThrough}>{active ? t("gear.captureAgain") : t("gear.capture")}</button>
      {#if active && !info?.has_code}
        <IconAction icon="tree" label={t("gear.treeImport")} onclick={onimporttree} disabled={clickThrough} />
      {/if}
    </div>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</section>

<style>
  .gear {
    display: grid;
    gap: var(--space-2);
    margin: var(--space-2) 0 var(--space-3);
    padding: var(--ui-pad-x);
    background: var(--ui-surface);
    border: 1px solid var(--ui-border-soft);
    border-radius: var(--ui-radius);
  }
  h3,
  h4 {
    margin: 0;
    font-family: var(--font-display);
    color: var(--heading-fg);
  }
  p {
    margin: 0;
  }
  .head {
    display: flex;
    align-items: center;
    gap: var(--space-2);
  }
  .who {
    align-items: center;
    font-weight: 700;
    color: var(--heading-fg);
  }
  /* Top right of the panel, so it never wraps under the actions at narrow widths. */
  .head :global(.forget) {
    margin-left: auto;
  }
  .bar {
    align-items: center;
  }
  .acts {
    display: flex;
    gap: 2px;
    margin-left: auto;
  }
  .step {
    font-size: var(--fs-md);
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  .alert {
    display: grid;
    gap: 6px;
    padding: var(--space-2);
    border: 1px solid var(--warn-line);
    border-radius: var(--ui-radius);
  }
  .ask {
    display: grid;
    gap: 6px;
  }
  .tree {
    display: grid;
    gap: 6px;
    padding-top: var(--space-2);
    border-top: 1px solid var(--line);
  }
</style>
