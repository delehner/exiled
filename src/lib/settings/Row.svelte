<script lang="ts">
  // One Ajustes row (change overlay-ia-personagem-hub, chunk C): icon, label, the control on the
  // right. `note` stays on screen as one short line (the "what is read or sent" disclosures,
  // the control's `aria-describedby` target `noteId`); `more` is longer help behind an (i).
  import type { Snippet } from "svelte";
  import { t } from "../i18n/index.svelte";
  import Hint from "../Hint.svelte";
  import LucideIcon from "../ui/LucideIcon.svelte";
  import type { LucideName } from "../ui/lucide";

  let {
    icon,
    label,
    labelFor,
    children,
    note,
    noteId,
    more,
    sub = false,
  }: {
    icon?: LucideName;
    label: string;
    /** The control's id, so a click on the label reaches it. */
    labelFor?: string;
    children: Snippet;
    note?: string;
    noteId?: string;
    more?: Snippet;
    /** An indented row under a toggle (categories of the guide). */
    sub?: boolean;
  } = $props();
</script>

<div class="srow" class:sub>
  <div class="line">
    {#if icon}<span class="ico"><LucideIcon name={icon} size={22} /></span>{/if}
    {#if labelFor}<label class="lbl" for={labelFor}>{label}</label>{:else}<span class="lbl">{label}</span>{/if}
    {#if more}<Hint name={t("common.moreInfo")}>{@render more()}</Hint>{/if}
    <span class="ctl">{@render children()}</span>
  </div>
  {#if note}<p class="snote" id={noteId}>{note}</p>{/if}
</div>

<style>
  .srow {
    padding: var(--gap-1) 0;
    border-bottom: 1px solid var(--line-soft);
  }
  .srow.sub {
    padding-left: 34px;
    border-bottom: 0;
  }
  .line {
    display: flex;
    align-items: center;
    gap: var(--gap-3);
    min-height: 52px;
  }
  .sub .line {
    min-height: var(--tap);
  }
  .ico {
    flex: none;
    display: inline-grid;
    color: var(--primary-strong);
  }
  .lbl {
    flex: 1;
    min-width: 0;
    font-size: var(--fs-label);
    color: var(--text);
    overflow-wrap: anywhere;
  }
  .sub .lbl {
    font-size: var(--fs-body);
  }
  .ctl {
    flex: none;
    display: inline-flex;
    align-items: center;
    gap: var(--gap-2);
    max-width: 62%;
  }
  .ctl :global(select),
  .ctl :global(input[type="text"]) {
    min-height: var(--tap);
    max-width: 100%;
    font-size: var(--fs-body);
  }
  .snote {
    margin: 0 0 var(--gap-2);
    padding-left: 34px;
    font-size: var(--fs-secondary);
    color: var(--text-muted);
  }
</style>
