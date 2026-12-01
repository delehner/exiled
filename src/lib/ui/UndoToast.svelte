<script lang="ts">
  import Icon from "../Icon.svelte";
  import { t } from "../i18n/index.svelte";
  import { UNDO_MS, cancelPending, pausePending, undo } from "../undo.svelte";

  // The undo toast (src/lib/undo.svelte.ts): what was just removed and "Undo", at the bottom of
  // the overlay, with a draining bar for the time left. Hover or focus pauses the countdown.
  const current = $derived(undo.current);
</script>

{#if current}
  {#key current.id}
    <div
      class="undo"
      role="status"
      data-testid="undo-toast"
      onpointerenter={() => pausePending(true)}
      onpointerleave={() => pausePending(false)}
      onfocusin={() => pausePending(true)}
      onfocusout={() => pausePending(false)}
    >
      <span class="ic"><Icon name="trash" size={16} /></span>
      <span class="msg">{current.message}</span>
      <button type="button" class="act" data-testid="undo-action" onclick={cancelPending}>
        <Icon name="undo" size={14} />{t("undo.action")}
      </button>
      <span class="bar" class:paused={current.paused} style:animation-duration="{UNDO_MS}ms" aria-hidden="true"></span>
    </div>
  {/key}
{/if}

<style>
  .undo {
    position: absolute;
    left: var(--pad-x);
    right: var(--pad-x);
    bottom: var(--space-3);
    z-index: 20;
    display: flex;
    align-items: center;
    gap: var(--ui-gap);
    padding: var(--ui-pad-y) var(--ui-pad-y) var(--ui-pad-y) var(--ui-pad-x);
    overflow: hidden;
    background: var(--ui-surface);
    border: 1px solid var(--ui-border);
    border-radius: var(--ui-radius);
    box-shadow: var(--frame-sm), var(--shadow);
    animation: rise var(--dur) ease-out;
  }
  .ic {
    flex: none;
    display: grid;
    color: var(--primary);
  }
  .msg {
    flex: 1;
    min-width: 0;
    font-size: var(--ui-title-fs);
    color: var(--ui-title);
    overflow-wrap: anywhere;
  }
  .act {
    flex: none;
  }
  /* The time left: a gold rule along the bottom edge that drains. */
  .bar {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    height: 2px;
    background: linear-gradient(90deg, var(--primary), var(--primary-strong));
    transform-origin: left;
    animation: drain linear forwards;
  }
  .bar.paused {
    animation-play-state: paused;
  }
  @keyframes drain {
    to {
      transform: scaleX(0);
    }
  }
  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(6px);
    }
  }
</style>
