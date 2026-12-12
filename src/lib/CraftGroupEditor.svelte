<script lang="ts">
  import IconAction from "./ui/IconAction.svelte";
  import { t } from "./i18n/index.svelte";
  import InfoTip from "./InfoTip.svelte";
  import LucideIcon from "./ui/LucideIcon.svelte";
  import Toggle from "./settings/Toggle.svelte";
  import { PRESET_NAME, fromPreset, groupTier, maxCount, presetOf, setTier, toggleMember } from "./craftGroups";
  import type { CraftGroup, CraftPreset, PoolMod } from "./domain";
  // The editor of one broadened target ("at least N of these mods"): a preset or mods ticked
  // from the pool of the base, the count, and an optional worst tier for all of them. The
  // presets come from the crafting data's own mod tags (`craft_presets`), never a typed list.
  let {
    group,
    pool,
    presets,
    disabled = false,
    onchange,
    ontoone,
    onremove,
  }: {
    group: CraftGroup;
    pool: PoolMod[];
    presets: CraftPreset[];
    disabled?: boolean;
    onchange: (next: CraftGroup) => void;
    /** Back to the plain single mod (its first member); absent for a group that never was one. */
    ontoone?: () => void;
    onremove: () => void;
  } = $props();

  const presetName = (id: string) => (PRESET_NAME[id] ? t(PRESET_NAME[id]) : id);

  const uid = $props.id();
  let query = $state("");
  const current = $derived(presetOf(group, presets));
  /** Mods to tick: the preset's own when one is chosen, else the whole pool (searchable). */
  let showAll = $state(false);
  const candidates = $derived.by(() => {
    const base = pool.filter((m) => !m.desecrated);
    const listed = new Set(group.members.map((m) => m.template));
    const preset = group.preset ? presets.find((p) => p.id === group.preset) : null;
    const wanted = preset ? new Set(preset.members) : null;
    const q = query.trim().toLowerCase();
    return base.filter(
      (m) => (showAll || !wanted ? true : wanted.has(m.template) || listed.has(m.template)) && (!q || m.template.toLowerCase().includes(q)),
    );
  });
  const limit = $derived(maxCount(group, pool));
  const tier = $derived(groupTier(group));
  const top = $derived(Math.max(3, ...group.members.map((m) => m.max_tier ?? 0)));
  const tooFew = $derived(group.count > limit);

  const ticked = (m: PoolMod) => group.members.some((x) => x.template === m.template);

  function choosePreset(id: string) {
    if (id === "") {
      showAll = true;
      onchange({ ...group, preset: null });
      return;
    }
    const p = presets.find((x) => x.id === id);
    if (!p) return;
    showAll = false;
    const next = fromPreset(p, pool, group.count, tier);
    next.count = Math.min(next.count, maxCount(next, pool));
    onchange(next);
  }
</script>

<div class="editor" role="group" aria-label={t("craft.group.editor")}>
  <label class="line">
    <span class="lbl">{t("craft.group.preset")}</span>
    <select value={current?.id ?? ""} onchange={(e) => choosePreset(e.currentTarget.value)} {disabled}>
      <option value="">{t("craft.group.presetNone")}</option>
      {#each presets as p (p.id)}<option value={p.id}>{presetName(p.id)} ({p.members.length})</option>{/each}
    </select>
  </label>
  <label class="line">
    <span class="lbl">{t("craft.group.atLeast")}</span>
    <select value={group.count} onchange={(e) => onchange({ ...group, count: Number(e.currentTarget.value) })} {disabled} aria-describedby="group-count-note">
      {#each Array.from({ length: Math.max(limit, group.count) }, (_, i) => i + 1) as n}<option value={n}>{n}</option>{/each}
    </select>
  </label>
  <div class="line">
    <label class="lbl" for="{uid}-tier">{t("craft.group.tier")}</label>
    <InfoTip label={t("craft.group.noteLabel")}>
      <p>{t("craft.group.note")}</p>
    </InfoTip>
    <select id="{uid}-tier" value={tier} onchange={(e) => onchange(setTier(group, e.currentTarget.value === "" ? null : Number(e.currentTarget.value)))} {disabled}>
      <option value={null}>{t("craft.anyTier")}</option>
      {#each Array.from({ length: top }, (_, i) => i + 1) as n}<option value={n}>T{n}+</option>{/each}
    </select>
  </div>
  {#if tooFew}<p id="group-count-note" class="warn" role="alert"><LucideIcon name="triangle-alert" size={18} />{t("craft.group.tooFew", { count: group.count, available: limit })}</p>{/if}

  {#if !group.preset || showAll}
    <label class="search">
      <span class="sr">{t("craft.group.search")}</span>
      <LucideIcon name="search" size={18} />
      <input type="search" bind:value={query} placeholder={t("craft.group.search")} {disabled} />
    </label>
  {/if}
  <ul class="members" aria-label={t("craft.group.members")}>
    {#each candidates.slice(0, 40) as m, i (m.group + m.template)}
      {@const id = `${uid}-m${i}`}
      <li class:on={ticked(m)}>
        <label class="m" for={id}>{m.template}</label>
        <Toggle {id} checked={ticked(m)} {disabled} onchange={(on) => onchange(toggleMember(group, m, on, pool, presets))} />
      </li>
    {/each}
  </ul>
  {#if candidates.length > 40}<p class="x-sec">{t("craft.custom.more", { count: candidates.length - 40 })}</p>{/if}
  {#if !pool.length}<p class="x-sec">{t("craft.group.noPool")}</p>{/if}

  <div class="actions">
    {#if group.preset && !showAll}<button class="x-chip" onclick={() => (showAll = true)} {disabled}><LucideIcon name="list" size={18} />{t("craft.group.more")}</button>{/if}
    {#if ontoone}<button class="x-chip" onclick={ontoone} {disabled}><LucideIcon name="undo-2" size={18} />{t("craft.group.toOne")}</button>{/if}
    <IconAction class="rm" icon="trash-2" tone="danger" label={t("craft.group.remove")} onclick={onremove} {disabled} />
  </div>
</div>

<style>
  .editor {
    display: flex;
    flex-direction: column;
    gap: var(--gap-2);
    margin: 0 0 var(--gap-3);
    padding: var(--gap-2) var(--gap-3) var(--gap-3);
    border: 1px solid var(--line-strong);
    border-left: 3px solid var(--primary);
    border-radius: var(--card-radius);
    background: var(--surface);
    font-size: var(--fs-body);
  }
  .line {
    display: flex;
    align-items: center;
    gap: var(--gap-2);
    min-height: var(--tap);
  }
  .lbl {
    flex: 1;
    min-width: 0;
    color: var(--text);
  }
  .line select {
    flex: none;
    max-width: 60%;
    min-height: var(--tap);
    font-size: var(--fs-body);
  }
  .members {
    display: flex;
    flex-direction: column;
    max-height: 300px;
    margin: 0;
    padding: 0;
    overflow-y: auto;
    list-style: none;
  }
  .members li {
    display: flex;
    align-items: center;
    gap: var(--gap-3);
    min-height: var(--tap);
    padding: 2px 0;
    border-bottom: 1px solid var(--line-soft);
  }
  .m {
    flex: 1;
    min-width: 0;
    color: var(--text-2);
    overflow-wrap: anywhere;
    cursor: pointer;
  }
  .members li.on .m {
    color: var(--r-magic);
  }
  .search {
    position: relative;
    display: flex;
    align-items: center;
    color: var(--text-muted);
  }
  .search :global(svg) {
    position: absolute;
    left: 12px;
    pointer-events: none;
  }
  .search input {
    flex: 1;
    min-height: var(--tap);
    padding-left: 38px;
    font-size: var(--fs-body);
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--gap-2);
  }
  .actions .x-chip {
    min-height: var(--tap);
  }
  .actions :global(.rm) {
    margin-left: auto;
  }
  .warn {
    display: flex;
    gap: var(--gap-2);
    align-items: flex-start;
    margin: 0;
    padding: var(--gap-2) var(--gap-3);
    color: var(--amber);
    background: var(--amber-bg);
    border: 1px solid var(--warn-line);
    border-radius: var(--card-radius);
  }
</style>
