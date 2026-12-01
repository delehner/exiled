<script lang="ts">
  import { t, type MessageKey } from "./i18n/index.svelte";
  import InfoTip from "./InfoTip.svelte";
  import { fromPreset, groupTier, maxCount, presetOf, setTier, toggleMember } from "./craftGroups";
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

  const PRESET_NAME: Record<string, MessageKey> = {
    elemental_resistance: "craft.preset.elemental_resistance",
    resistance: "craft.preset.resistance",
    attribute: "craft.preset.attribute",
    flat_elemental_damage: "craft.preset.flat_elemental_damage",
    flat_damage: "craft.preset.flat_damage",
    skill_levels: "craft.preset.skill_levels",
    elemental_damage_percent: "craft.preset.elemental_damage_percent",
    damage_percent: "craft.preset.damage_percent",
    life_and_energy_shield: "craft.preset.life_and_energy_shield",
    defences: "craft.preset.defences",
    critical: "craft.preset.critical",
  };
  const presetName = (id: string) => (PRESET_NAME[id] ? t(PRESET_NAME[id]) : id);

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
  <div class="row">
    <label>
      {t("craft.group.preset")}
      <select value={current?.id ?? ""} onchange={(e) => choosePreset(e.currentTarget.value)} {disabled}>
        <option value="">{t("craft.group.presetNone")}</option>
        {#each presets as p (p.id)}<option value={p.id}>{presetName(p.id)} ({p.members.length})</option>{/each}
      </select>
    </label>
    <label>
      {t("craft.group.atLeast")}
      <select value={group.count} onchange={(e) => onchange({ ...group, count: Number(e.currentTarget.value) })} {disabled} aria-describedby="group-count-note">
        {#each Array.from({ length: Math.max(limit, group.count) }, (_, i) => i + 1) as n}<option value={n}>{n}</option>{/each}
      </select>
    </label>
    <label>
      {t("craft.group.tier")}
      <select value={tier} onchange={(e) => onchange(setTier(group, e.currentTarget.value === "" ? null : Number(e.currentTarget.value)))} {disabled}>
        <option value={null}>{t("craft.anyTier")}</option>
        {#each Array.from({ length: top }, (_, i) => i + 1) as n}<option value={n}>T{n}+</option>{/each}
      </select>
    </label>
    <InfoTip label={t("craft.group.noteLabel")}>
      <p>{t("craft.group.note")}</p>
    </InfoTip>
  </div>
  {#if tooFew}<p id="group-count-note" class="warn" role="alert">{t("craft.group.tooFew", { count: group.count, available: limit })}</p>{/if}

  {#if !group.preset || showAll}
    <label class="search">
      <span class="sr">{t("craft.group.search")}</span>
      <input type="search" bind:value={query} placeholder={t("craft.group.search")} {disabled} />
    </label>
  {:else}
    <button class="text" onclick={() => (showAll = true)} {disabled}>{t("craft.group.more")}</button>
  {/if}
  <ul class="members" aria-label={t("craft.group.members")}>
    {#each candidates.slice(0, 40) as m (m.group + m.template)}
      <li>
        <label>
          <input type="checkbox" checked={ticked(m)} {disabled} onchange={(e) => onchange(toggleMember(group, m, e.currentTarget.checked, pool, presets))} />
          <span class="m">{m.template}</span>
        </label>
      </li>
    {/each}
  </ul>
  {#if candidates.length > 40}<p class="note">{t("craft.custom.more", { count: candidates.length - 40 })}</p>{/if}
  {#if !pool.length}<p class="note">{t("craft.group.noPool")}</p>{/if}

  <div class="actions">
    {#if ontoone}<button class="text" onclick={ontoone} {disabled}>{t("craft.group.toOne")}</button>{/if}
    <button class="text" onclick={onremove} {disabled}>{t("craft.group.remove")}</button>
  </div>
</div>

<style>
  .editor {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin: 0 0 8px;
    padding: 6px 8px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface-2);
    font-size: var(--fs-xs);
  }
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 6px 10px;
  }
  .row label {
    display: flex;
    flex-direction: column;
    gap: 2px;
    color: var(--text-muted);
  }
  .members {
    display: flex;
    flex-direction: column;
    gap: 2px;
    max-height: 180px;
    margin: 0;
    padding: 0;
    overflow-y: auto;
    list-style: none;
  }
  .members label {
    display: flex;
    gap: 6px;
    align-items: baseline;
    color: var(--r-magic);
  }
  .m {
    overflow-wrap: anywhere;
  }
  .search input {
    width: 100%;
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
    gap: 8px;
    flex-wrap: wrap;
  }
  .note {
    margin: 0;
    color: var(--text-muted);
  }
  .warn {
    margin: 0;
    padding: 2px 6px;
    color: var(--warn);
    background: var(--warn-bg);
    border: 1px solid var(--warn-line);
    border-radius: var(--radius);
  }
</style>
