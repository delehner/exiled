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
  import LucideIcon from "./ui/LucideIcon.svelte";
  import type { StepState } from "./types";

  // `primary`: the first capture is this screen's primary button (Equip. with no build); with a
  // build, the price is, and capture stays a chip (one primary per screen).
  let { clickThrough, onimporttree, primary = true }: { clickThrough: boolean; onimporttree: () => void; primary?: boolean } = $props();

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
    <h3 id="gear-title" class="x-cap">{t("gear.title")}</h3>
    {#if !session && !asking}<Hint name={t("gear.tipLabel")}><p>{t("gear.notDetected")}</p></Hint>{/if}
    {#if active && !session && !asking}
      <ConfirmAction class="forget" label={t("gear.forget")} testid="forget-character" onconfirm={() => call("forget_character", { name: active.name })} />
    {/if}
  </div>

  {#if session}
    <div class="walk" role="group" aria-label={t("gear.panelLabel")}>
      {#if session.current}
        <p class="step" role="status">
          <LucideIcon name="mouse-pointer-2" size={20} />
          <span class="st"><b>{slotName(session.current)}</b><span class="x-sec">{t("gear.line", { done: Math.min(done + 1, session.steps.length), total: session.steps.length })}</span></span>
          {#if currentHotkeys.price_check}<kbd>{currentHotkeys.price_check}</kbd>{/if}
          <Hint name={t("gear.tipLabel")}>
            <p>{t("gear.character", { name: session.character.name, class: session.character.class })}</p>
            <p>{t("gear.noHotkey", { slot: slotName(session.current) })}</p>
            <p>{t("gear.notDetectedShort")}</p>
            {#if !session.single}<p>{t("gear.hintClick")}</p>{/if}
          </Hint>
        </p>
        <p class="count"><span class="x-badge gold">{done}/{session.steps.length}</span></p>
      {:else}
        <p class="step" role="status"><LucideIcon name="circle-check" size={20} /><span>{t("gear.doneTitle")}</span></p>
      {/if}

      {#if session.mismatch}
        <div class="alert" role="alert">
          <p class="note"><LucideIcon name="triangle-alert" size={20} /><span>{t("gear.mismatch", { item: session.mismatch.item, class: session.mismatch.item_class ?? "?", slot: slotName(session.mismatch.slot) })}</span></p>
          <div class="row">
            <button type="button" class="x-chip tap" onclick={() => call("capture_confirm")}><LucideIcon name="check" size={18} />{t("gear.mismatchKeep")}</button>
            <button type="button" class="x-chip tap" onclick={() => call("capture_reject")}><LucideIcon name="refresh-cw" size={18} />{t("gear.mismatchRetry")}</button>
          </div>
        </div>
      {:else if gear.notice}
        <p class="row" role="status">
          <span class="x-badge amber"><LucideIcon name="triangle-alert" size={16} />{gear.notice === "not_game" ? t("f2.notGame") : gear.notice === "not_item" ? t("gear.notItem") : gear.notice === "retry" ? t("gear.retry") : gear.notice === "not_equipped" ? t("gear.notEquipped") : gear.notice === "uncalibrated" ? t("gear.uncalibrated") : t("gear.finishedHint")}</span>
        </p>
      {/if}

      <SlotGrid {cells} selected={session.current} onselect={(slot) => call("capture_redo", { slot })} />

      {#if session.done}
        <button type="button" class="x-btn" onclick={() => call("capture_finish", { early: false })}><LucideIcon name="save" size={20} />{t("gear.save")}</button>
      {/if}
      <!-- The step controls, each a labelled 44 px chip (never an unlabeled glyph). -->
      <div class="row steps">
        <button type="button" class="x-chip tap" onclick={() => call("capture_back")} disabled={!anyCaptured}><LucideIcon name="chevron-left" size={18} />{t("gear.back")}</button>
        {#if session.current}
          <button type="button" class="x-chip tap" title={t("gear.skip")} onclick={() => call("capture_skip")}><LucideIcon name="skip-forward" size={18} />{t("gear.skip.short")}</button>
          <button type="button" class="x-chip tap" title={t("gear.empty")} onclick={() => call("capture_empty")}><LucideIcon name="ban" size={18} />{t("gear.empty.short")}</button>
        {/if}
        {#if !session.done && anyCaptured && !session.single}
          <button type="button" class="x-chip tap" title={t("gear.saveSoFar")} onclick={() => call("capture_finish", { early: true })}><LucideIcon name="save" size={18} />{t("gear.saveSoFar.short")}</button>
        {/if}
        <button type="button" class="x-chip tap stop" title={t("gear.cancel")} onclick={() => call("capture_cancel")}><LucideIcon name="x" size={18} />{t("gear.cancel.short")}</button>
      </div>
      {#if session.done && !session.single && !info?.has_code}
        <div class="tree">
          <p class="note"><LucideIcon name="network" size={20} /><span>{t("gear.treeTitle")}</span> <Hint name={t("gear.treeTitle")}><p>{t("gear.treeBody")}</p></Hint></p>
          <button type="button" class="x-chip tap" onclick={onimporttree} disabled={clickThrough}><LucideIcon name="arrow-down-to-line" size={18} />{t("gear.treeImport")}</button>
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
      <p class="q"><LucideIcon name="user-round" size={20} /><span>{t("gear.who.title")}</span> <Hint name={t("gear.who.title")}><p>{t("gear.who.help")}</p></Hint></p>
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
      <button class={primary ? "x-btn" : "x-chip tap"} type="submit" disabled={!canStart || clickThrough}><LucideIcon name="play" size={primary ? 20 : 18} />{t("gear.who.start")}</button>
      <button type="button" class="x-chip tap" onclick={() => (asking = false)}><LucideIcon name="x" size={18} />{t("common.cancel")}</button>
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
        {/if}
        {#if newest !== null && oldest !== null}
          <span class="x-badge"><LucideIcon name="camera" size={16} />{t("gear.captured", { when: when(newest) })}</span>
          {#if oldest !== newest}<span class="x-badge amber"><LucideIcon name="clock" size={16} />{t("gear.oldest", { when: when(oldest) })}</span>{/if}
        {/if}
      </div>
    {:else}
      <p class="note"><LucideIcon name="camera" size={20} /><span>{t("gear.none")}</span></p>
    {/if}
    <div class="row">
      {#if primary && !active}
        <button class="x-btn" onclick={begin} disabled={clickThrough}><LucideIcon name="camera" size={20} />{t("gear.capture")}</button>
      {:else}
        <button type="button" class="x-chip tap" onclick={begin} disabled={clickThrough}><LucideIcon name="camera" size={18} />{active ? t("gear.captureAgain.short") : t("gear.capture")}</button>
      {/if}
      {#if active && !info?.has_code}
        <button type="button" class="x-chip tap" onclick={onimporttree} disabled={clickThrough}><LucideIcon name="network" size={18} />{t("gear.treeImport")}</button>
      {/if}
    </div>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</section>

<style>
  .gear {
    display: grid;
    gap: var(--gap-3);
    margin: var(--gap-3) 0;
    padding: var(--gap-3) var(--gap-4);
    background: var(--surface);
    border: 1px solid var(--line-strong);
    border-radius: var(--card-radius);
    font-size: var(--fs-body);
  }
  /* The v2 caption: no gold rule under it (the global h3 draws one). */
  h3.x-cap {
    flex: 1;
    min-width: 0;
    margin: 0;
    padding: 0;
    background: none;
  }
  p {
    margin: 0;
  }
  .head {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
  }
  .walk,
  .ask {
    display: grid;
    gap: var(--gap-3);
  }
  .step,
  .note,
  .q {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    font-size: var(--fs-body);
    color: var(--text);
  }
  .step > :global(svg),
  .q > :global(svg) {
    flex: none;
    color: var(--primary-strong);
  }
  .note {
    align-items: flex-start;
    color: var(--text-2);
  }
  .note > :global(svg) {
    flex: none;
    margin-top: 1px;
  }
  .st {
    display: grid;
    flex: 1;
    min-width: 0;
  }
  .st b {
    font-size: var(--fs-label);
    color: var(--primary-strong);
  }
  .count {
    display: flex;
    justify-content: flex-end;
    margin-top: calc(-1 * var(--gap-2));
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-2);
  }
  .tap {
    min-height: var(--tap);
  }
  .stop {
    color: var(--red);
  }
  .alert {
    display: grid;
    gap: var(--gap-2);
    padding: var(--gap-3);
    background: var(--amber-bg);
    border: 1px solid var(--amber);
    border-radius: var(--card-radius);
  }
  .ask label {
    font-size: var(--fs-body);
    color: var(--text-2);
  }
  .ask select,
  .ask input,
  .who select {
    min-height: var(--tap);
    font-size: var(--fs-body);
  }
  .ask .x-chip {
    justify-self: start;
  }
  .tree {
    display: grid;
    justify-items: start;
    gap: var(--gap-2);
    padding-top: var(--gap-3);
    border-top: 1px solid var(--line);
  }
  .error {
    color: var(--red);
  }
</style>
