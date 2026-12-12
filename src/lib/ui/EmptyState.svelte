<script lang="ts">
  import type { Snippet } from "svelte";
  import LucideIcon from "./LucideIcon.svelte";
  import { lucideOf, type AnyIcon } from "./lucide";

  // Nothing to show yet, or it failed: an icon, one short line and, when there is one, the action
  // that fixes it (`children`: usually one primary button). `tone="error"` is announced (role=alert).
  let {
    icon = "pointer",
    text,
    detail,
    tone = "empty",
    children,
  }: { icon?: AnyIcon; text: string; detail?: string; tone?: "empty" | "error"; children?: Snippet } = $props();
</script>

<div class="empty {tone}" role={tone === "error" ? "alert" : undefined}>
  <span class="ic"><LucideIcon name={lucideOf(icon)} size={28} /></span>
  <p class="t">{text}</p>
  {#if detail}<p class="d">{detail}</p>{/if}
  {#if children}<div class="a">{@render children()}</div>{/if}
</div>

<style>
  .empty {
    display: grid;
    justify-items: center;
    gap: 4px;
    margin: var(--space-2) 0;
    padding: var(--space-3) var(--ui-pad-x);
    text-align: center;
    background: var(--ui-surface);
    border: 1px dashed var(--ui-border-soft);
    border-radius: var(--ui-radius);
  }
  .empty.error {
    border-style: solid;
    border-color: color-mix(in srgb, var(--danger) 60%, transparent);
  }
  .ic {
    color: var(--primary);
  }
  .error .ic {
    color: var(--danger);
  }
  .t {
    margin: 0;
    font-size: var(--fs-body);
    color: var(--ui-title);
  }
  .error .t {
    color: var(--danger);
  }
  .d {
    margin: 0;
    font-size: var(--fs-secondary);
    color: var(--ui-detail);
  }
  .a {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: var(--ui-gap);
    margin-top: 4px;
  }
</style>
