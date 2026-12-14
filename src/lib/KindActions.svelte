<script lang="ts">
  // What F2 offers beyond the price, by kind of item (`domain::kind`): where to use a piece of
  // gear, what a gem means for the build, what a rune or omen does, and the note for things F2
  // cannot identify. Everything here works on the item the last press already read.
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { t } from "./i18n/index.svelte";
  import { slotName } from "./i18n/names";
  import Chip from "./ui/Chip.svelte";
  import LucideIcon from "./ui/LucideIcon.svelte";
  import Hint from "./Hint.svelte";
  import { CLASS_SUGGESTIONS } from "./classes";
  import { gear, activeCharacter } from "./gear.svelte";
  import type { BuildEdits, GemCheck, Item, KindInfo } from "./types";

  let { item, info, clickThrough }: { item: Item; info: KindInfo; clickThrough: boolean } = $props();

  const has = (a: KindInfo["actions"][number]) => info.actions.includes(a);

  // The first valid slot with nothing captured, else the first valid one (the backend lists only slots
  // the class can use: a two-hander never offers the off-hand).
  let slot = $state("");
  $effect(() => {
    const taken = new Set(activeCharacter(gear.info)?.slots.map((s) => s.slot) ?? []);
    slot = info.slots.find((s) => !taken.has(s)) ?? info.slots[0] ?? "";
  });

  // No character known yet: pick one right here (one click for a saved one), then the item is saved.
  let asking = $state(false);
  let newName = $state("");
  let newClass = $state("");
  function ask() {
    asking = true;
    newClass = gear.info?.log_class ?? "";
  }
  async function useAs(who?: { name: string; class: string }) {
    asking = false;
    await run("use_as_current", { slot, name: who?.name ?? null, class: who?.class ?? null }, t("kind.usedAsCurrent", { slot: slotName(slot) }));
  }
  let overridden = $state<string[]>([]);
  let message = $state<string | null>(null);
  let error = $state<string | null>(null);
  let gem = $state<GemCheck | null>(null);

  $effect(() => {
    invoke<BuildEdits>("get_build_edits").then((e) => (overridden = e.targets.map((t) => t.slot))).catch(() => {});
    const un = listen<BuildEdits>("build-targets-changed", (e) => (overridden = e.payload.targets.map((t) => t.slot)));
    return () => void un.then((f) => f());
  });

  async function loadGem() {
    if (!has("gem_in_build") || info.uncut) {
      gem = null;
      return;
    }
    gem = await invoke<GemCheck>("gem_in_build", { item }).catch(() => null);
  }
  $effect(() => {
    void item;
    void info;
    loadGem();
  });

  const ERRORS: Record<string, "kind.err.noCharacter" | "kind.err.misfit" | "kind.err.noItem" | "gear.notEquipped" | "gear.uncalibrated" | "f2.notGame"> = {
    no_character: "kind.err.noCharacter",
    misfit: "kind.err.misfit",
    no_item: "kind.err.noItem",
    not_equipped: "gear.notEquipped",
    uncalibrated: "gear.uncalibrated",
    not_game: "f2.notGame",
  };

  async function run(cmd: string, args: Record<string, unknown>, done: string) {
    message = null;
    error = null;
    try {
      await invoke(cmd, args);
      message = done;
      await loadGem();
    } catch (e) {
      if (String(e) === "unknown_character") {
        ask();
        return;
      }
      const key = ERRORS[String(e)];
      error = key ? t(key) : String(e);
    }
  }

  const effectProps = $derived((item.properties ?? []).filter((p) => !["Stack Size", "Limited to"].includes(p.name)));
</script>

{#if has("use_as_current") || has("set_build_target")}
  <section class="use" aria-label={t("kind.useTitle")}>
    {#if info.slots.length > 1}
      <select id="kind-slot" bind:value={slot} aria-label={t("kind.slot")}>
        {#each info.slots as s (s)}<option value={s}>{slotName(s)}</option>{/each}
      </select>
    {/if}
    {#if has("use_as_current")}
      <button class="x-chip" type="button" title={t("kind.useAsCurrent")} disabled={clickThrough || !slot} onclick={() => run("use_as_current", { slot, name: null, class: null }, t("kind.usedAsCurrent", { slot: slotName(slot) }))}
        ><LucideIcon name="arrow-down-to-line" size={18} />{t("price.use", { slot: slotName(slot) })}</button
      >
    {/if}
    {#if has("set_build_target")}
      <button class="x-chip" type="button" title={t("kind.setTarget")} disabled={clickThrough || !slot} onclick={() => run("set_build_target", { slot }, t("kind.targetSet", { slot: slotName(slot) }))}
        ><LucideIcon name="flag" size={18} />{t("price.target")}</button
      >
    {/if}
    {#if overridden.includes(slot)}
      <button class="x-chip" type="button" disabled={clickThrough} onclick={() => run("restore_build_target", { slot }, t("kind.targetRestored", { slot: slotName(slot) }))}
        ><LucideIcon name="undo-2" size={18} />{t("kind.restoreTarget")}</button
      >
    {/if}
  </section>
{/if}

{#if has("gem_info")}
  <section class="kind" aria-label={t("kind.gemTitle")}>
    {#if info.uncut}
      <p class="muted">{t("kind.uncut")}</p>
    {:else}
      <p class="row">
        {#if item.gem_level}<Chip tone="info">{t("kind.gemLevel", { level: item.gem_level })}</Chip>{/if}
        {#if item.quality}<Chip tone="magic">{t("kind.gemQuality", { quality: item.quality })}</Chip>{/if}
      </p>
      {#if gem}
        {#if gem.uses.length}
          <p role="status">
            <Chip tone="ok" icon="check">{t("kind.inBuild")}</Chip>
            {#each gem.uses as u}<span class="muted">{u.support ? t("kind.asSupport") : t("kind.asSkill")}: {u.skills.join(", ") || "—"}</span>{/each}
          </p>
        {:else if gem.local}
          <p role="status"><Chip tone="info" icon="plus">{t("kind.addedLocal")}</Chip></p>
        {:else}
          <p role="status"><Chip tone="neutral" dashed>{t("kind.notInBuild")}</Chip></p>
          {#if has("add_gem_to_build")}
            <button type="button" class="x-chip tap" disabled={clickThrough} onclick={() => run("add_gem_to_build", {}, t("kind.gemAdded"))}><LucideIcon name="plus" size={18} />{t("kind.addGem")}</button>
          {/if}
        {/if}
      {/if}
    {/if}
  </section>
{/if}

{#if has("what_it_does")}
  <details class="kind does">
    <summary><LucideIcon name="chevron-right" size={18} />{t("kind.doesTitle")}</summary>
    {#each effectProps as p}<p>{p.name}: {p.value}</p>{/each}
    {#each info.effect as line}<p>{line}</p>{/each}
    {#if !effectProps.length && !info.effect.length}<p class="muted">{t("kind.doesNone")}</p>{/if}
  </details>
{/if}

{#if info.kind === "quest"}
  <section class="kind" role="status">
    <Hint tip={t("kind.questNote")} />
  </section>
{/if}

{#if has("not_copyable")}
  <section class="kind" role="status">
    <p class="line"><LucideIcon name="info" size={18} />{t("kind.notCopyable")}</p>
  </section>
{/if}

{#if asking}
  <form class="kind" onsubmit={(e) => { e.preventDefault(); if (newName.trim() && newClass.trim()) void useAs({ name: newName.trim(), class: newClass.trim() }); }}>
    <p class="row">
      <strong>{t("gear.who.title")}</strong>
      <Hint name={t("gear.who.title")}><p>{t("gear.who.help")}</p></Hint>
    </p>
    {#if gear.info?.characters.length}
      <div class="row">
        {#each gear.info.characters as c (c.name)}
          <button type="button" class="x-chip tap" disabled={clickThrough} onclick={() => useAs({ name: c.name, class: c.class })}><LucideIcon name="user-round" size={18} />{t("gear.character", { name: c.name, class: c.class })}</button>
        {/each}
      </div>
    {/if}
    <div class="row">
      <input type="text" bind:value={newName} maxlength="40" placeholder={t("gear.who.name")} aria-label={t("gear.who.name")} autocomplete="off" spellcheck="false" />
      <input type="text" list="kind-classes" bind:value={newClass} maxlength="40" placeholder={t("gear.who.class")} aria-label={t("gear.who.class")} autocomplete="off" />
      <datalist id="kind-classes">{#each CLASS_SUGGESTIONS as c}<option value={c}></option>{/each}</datalist>
      <button class="x-chip tap" type="submit" disabled={clickThrough || !newName.trim() || !newClass.trim()}><LucideIcon name="check" size={18} />{t("gear.who.start")}</button>
    </div>
  </form>
{/if}
{#if message}<p class="row" role="status"><Chip tone="ok" icon="circle-check">{message}</Chip></p>{/if}
{#if error}<p class="row" role="alert"><Chip tone="error" icon="triangle-alert">{error}</Chip></p>{/if}

<style>
  .use {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-2);
  }
  .use .x-chip {
    min-height: var(--tap);
    font-size: var(--fs-body);
  }
  .use select {
    min-height: var(--tap);
    font-size: var(--fs-body);
  }
  .kind {
    display: grid;
    gap: var(--gap-2);
    padding: var(--gap-3);
    font-size: var(--fs-body);
    background: linear-gradient(180deg, var(--surface-2), var(--surface));
    border: 1px solid var(--line-strong);
    border-radius: var(--card-radius);
  }
  .tap {
    min-height: var(--tap);
    justify-self: start;
  }
  .kind input[type="text"] {
    min-height: var(--tap);
    font-size: var(--fs-body);
  }
  .line {
    display: flex;
    align-items: flex-start;
    gap: var(--gap-2);
    color: var(--text-2);
  }
  .line :global(.lucide) {
    margin-top: 2px;
    color: var(--primary);
  }
  p {
    margin: 0;
  }
  .does summary {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    min-height: 32px;
    list-style: none;
    cursor: pointer;
    color: var(--text);
  }
  .does summary::-webkit-details-marker {
    display: none;
  }
  .does summary :global(.lucide) {
    color: var(--primary);
    transition: transform var(--dur) ease;
  }
  .does[open] summary :global(.lucide) {
    transform: rotate(90deg);
  }
  .does[open] summary {
    margin-bottom: var(--gap-1);
  }
  .does p {
    color: var(--text-2);
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
  }
  .muted {
    font-size: var(--fs-secondary);
    color: var(--text-muted);
  }
</style>
