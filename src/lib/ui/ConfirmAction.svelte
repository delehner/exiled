<script lang="ts">
  import { onDestroy, tick } from "svelte";
  import LucideIcon from "./LucideIcon.svelte";
  import type { AnyIcon } from "./lucide";
  import { t } from "../i18n/index.svelte";
  import IconAction from "./IconAction.svelte";

  // A destructive action asked twice, at the button itself (change inputs-monkey-hideout,
  // replacing the undo toast): the first click turns the icon, in place, into "Remove?"
  // with ✓ Confirm and ✕ Cancel. ✓ runs `onconfirm` at once (nothing deferred, nothing
  // pending); ✕, Esc, a click anywhere else or about 5 s without an answer go back to the
  // icon and nothing happens.
  let {
    icon = "trash",
    label,
    tip,
    prompt,
    disabled = false,
    size = 18,
    onconfirm,
    class: cls = "",
    testid = "confirm",
  }: {
    icon?: AnyIcon;
    /** The action's name (tooltip and accessible name of the icon), e.g. "Remove build". */
    label: string;
    /** A longer tooltip for the icon. */
    tip?: string;
    /** The question; "Remove?" by default. */
    prompt?: string;
    disabled?: boolean;
    size?: number;
    onconfirm: () => unknown;
    class?: string;
    /** Prefix of the test ids: `<testid>-ask`, `-yes`, `-no`. */
    testid?: string;
  } = $props();

  const CONFIRM_MS = 5000;

  let asking = $state(false);
  let root = $state<HTMLElement | null>(null);
  let timer: ReturnType<typeof setTimeout> | undefined;

  function stop() {
    clearTimeout(timer);
    window.removeEventListener("pointerdown", outside, true);
    window.removeEventListener("keydown", onKey, true);
  }

  async function ask() {
    if (disabled) return;
    asking = true;
    timer = setTimeout(() => cancel(), CONFIRM_MS);
    window.addEventListener("pointerdown", outside, true);
    window.addEventListener("keydown", onKey, true);
    await tick();
    root?.querySelector<HTMLButtonElement>("button.no")?.focus();
  }

  async function cancel(refocus = true) {
    if (!asking) return;
    stop();
    const hadFocus = !!root && root.contains(document.activeElement);
    asking = false;
    await tick();
    if (refocus && hadFocus) root?.querySelector<HTMLButtonElement>("button")?.focus();
  }

  async function confirm() {
    if (!asking) return;
    stop();
    asking = false;
    await tick();
    // Keyboard users keep their place when the item stays (e.g. the command failed).
    if (root?.isConnected && document.activeElement === document.body) root.querySelector<HTMLButtonElement>("button")?.focus();
    void onconfirm();
  }

  /** Tabbing away from the question cancels it, like a click elsewhere. */
  function onfocusout(e: FocusEvent) {
    if (asking && root && e.relatedTarget instanceof Node && !root.contains(e.relatedTarget)) void cancel(false);
  }

  function outside(e: PointerEvent) {
    if (root && !root.contains(e.target as Node)) void cancel(false);
  }

  function onKey(e: KeyboardEvent) {
    // Only while the focus is on the question (or nowhere): Esc elsewhere keeps its own job.
    if (e.key === "Escape" && (document.activeElement === document.body || root?.contains(document.activeElement))) {
      e.preventDefault();
      e.stopPropagation();
      void cancel();
    }
  }

  $effect(() => {
    if (disabled && asking) void cancel(false);
  });

  onDestroy(stop);
</script>

<span class="confirm {cls}" bind:this={root} {onfocusout}>
  {#if asking}
    <span class="ask" role="group" aria-label={label} data-testid="{testid}-row">
      <span class="q">{prompt ?? t("confirm.prompt")}</span>
      <button type="button" class="yes" data-testid="{testid}-yes" onclick={confirm}>
        <LucideIcon name="check" size={16} />{t("confirm.yes")}
      </button>
      <button type="button" class="no" data-testid="{testid}-no" onclick={() => cancel()}>
        <LucideIcon name="x" size={16} />{t("confirm.no")}
      </button>
    </span>
  {:else}
    <IconAction {icon} tone="danger" {label} {tip} {size} {disabled} data-testid="{testid}-ask" onclick={ask} />
  {/if}
</span>

<style>
  .confirm {
    display: inline-flex;
    align-items: center;
    max-width: 100%;
  }
  .ask {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-1);
    animation: in var(--dur, 120ms) ease-out;
  }
  .q {
    font-size: var(--fs-secondary);
    color: var(--danger);
    font-weight: 600;
    white-space: nowrap;
  }
  .ask button {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    min-height: var(--chip-h);
    padding: 0 12px;
    font-size: var(--fs-secondary);
    border-radius: calc(var(--chip-h) / 2);
    white-space: nowrap;
  }
  .ask .yes {
    color: var(--danger);
    border-color: var(--danger);
  }
  .ask .yes:hover {
    color: var(--text);
    background: color-mix(in srgb, var(--danger) 30%, transparent);
  }
  @keyframes in {
    from {
      opacity: 0;
    }
  }
</style>
