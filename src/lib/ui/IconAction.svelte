<script lang="ts">
  import type { HTMLButtonAttributes } from "svelte/elements";
  import Icon, { type IconName } from "../Icon.svelte";

  // An icon-only action, like the ✓ and ✕ of the guide's pill: the word lives in the tooltip
  // and in the accessible name (`label`), never on screen; `tip` is a longer tooltip if needed. `tone` colours the hover (ok: a
  // confirm, danger: a removal). Any other attribute (aria-*, data-testid, disabled) passes through.
  let {
    icon,
    label,
    tip,
    tone = "neutral",
    size = 16,
    pressed,
    class: cls = "",
    ...rest
  }: {
    icon: IconName;
    label: string;
    tip?: string;
    tone?: "neutral" | "ok" | "danger" | "accent";
    size?: number;
    pressed?: boolean;
    class?: string;
  } & Omit<HTMLButtonAttributes, "aria-label" | "title" | "class"> = $props();
</script>

<button type="button" class="act {tone} {cls}" aria-label={label} title={tip ?? label} aria-pressed={pressed} {...rest}>
  <Icon name={icon} {size} />
</button>

<style>
  .act {
    flex: none;
    display: inline-grid;
    place-items: center;
    width: var(--ui-action);
    height: var(--ui-action);
    min-width: 0;
    margin: 0;
    padding: 0;
    color: var(--ui-detail);
    background: transparent;
    border: 1px solid transparent;
    border-radius: var(--ui-radius-pill);
    box-shadow: none;
  }
  .act:hover:not(:disabled) {
    color: var(--primary-strong);
    border-color: var(--ui-border);
    box-shadow: none;
  }
  .act.accent {
    color: var(--primary-strong);
  }
  .act.ok:hover:not(:disabled) {
    color: var(--success);
    border-color: currentColor;
  }
  .act.danger:hover:not(:disabled) {
    color: var(--danger);
    border-color: currentColor;
  }
  .act[aria-pressed="true"] {
    color: var(--primary-strong);
    border-color: var(--ui-border-hot);
    background: var(--primary-faint);
  }
  .act:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 0;
  }
</style>
