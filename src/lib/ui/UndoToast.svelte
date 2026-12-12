<script lang="ts">
  // The one "Desfazer" toast (change overlay-ia-personagem-hub), mounted once by the shell at the
  // bottom of the panel. Offers come from `offerUndo` (src/lib/undo.svelte.ts).
  import { t } from "../i18n/index.svelte";
  import LucideIcon from "./LucideIcon.svelte";
  import { dismissUndo, holdUndo, runUndo, undoState } from "../undo.svelte";
</script>

{#if undoState.current}
  {@const offer = undoState.current}
  {#key offer.id}
    <div
      class="toast"
      role="status"
      data-testid="undo-toast"
      onpointerenter={() => holdUndo(true, "pointer")}
      onpointerleave={() => holdUndo(false, "pointer")}
      onfocusin={() => holdUndo(true, "focus")}
      onfocusout={() => holdUndo(false, "focus")}
    >
      <LucideIcon name={offer.icon} size={22} />
      <span class="msg">{offer.message}</span>
      <button type="button" class="x-chip undo" disabled={undoState.busy} onclick={runUndo} data-testid="undo-run">
        <LucideIcon name="undo-2" size={18} />{t("undo.action")}
      </button>
      <button type="button" class="close" aria-label={t("undo.dismiss")} title={t("undo.dismiss")} onclick={() => dismissUndo(offer.id)}>
        <LucideIcon name="x" size={18} />
      </button>
    </div>
  {/key}
{/if}

<style>
  .toast {
    position: absolute;
    left: var(--screen-pad);
    right: var(--screen-pad);
    bottom: var(--screen-pad);
    z-index: 4;
    display: flex;
    align-items: center;
    gap: var(--gap-3);
    min-height: 56px;
    padding: 6px 6px 6px var(--screen-pad);
    color: var(--text);
    background: var(--toast-bg);
    border: 1px solid var(--primary);
    border-radius: var(--card-radius);
    box-shadow: 0 10px 30px -6px #000;
  }
  .msg {
    flex: 1;
    min-width: 0;
    font-size: var(--fs-label);
    overflow-wrap: anywhere;
  }
  .undo {
    flex: none;
    min-height: var(--tap);
  }
  .close {
    flex: none;
    width: var(--tap);
    height: var(--tap);
    padding: 0;
    color: var(--text-2);
    background: none;
    border-color: transparent;
  }
</style>
