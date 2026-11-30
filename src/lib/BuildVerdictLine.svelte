<script lang="ts">
  // "For your build" on the price view: is the checked item (often a vendor item) an
  // upgrade, a good crafting base or not useful for the imported build.
  //
  // Policy: memory only (`get_build_verdict` reads the last check, the build and the
  // crafting data if loaded). No new Ctrl+C, no clipboard read, no trade search.
  import { invoke } from "@tauri-apps/api/core";
  import type { BuildVerdict } from "./domain";

  /** Changes with every price check, so the verdict is read again. */
  let { check }: { check: unknown } = $props();

  let verdict = $state<BuildVerdict | null>(null);

  $effect(() => {
    void check;
    let stale = false;
    verdict = null;
    invoke<BuildVerdict | null>("get_build_verdict")
      .then((v) => {
        if (!stale) verdict = v;
      })
      .catch((e) => console.warn("could not check the item for the build", e));
    return () => (stale = true);
  });

  const LABEL: Record<BuildVerdict["kind"], string> = {
    upgrade: "Upgrade",
    useful: "Useful",
    crafting_base: "Crafting base",
    not_useful: "Not useful",
  };
</script>

{#if verdict}
  <p class="verdict {verdict.kind}" role="status">
    <span class="label">For your build: {LABEL[verdict.kind]}</span>
    {verdict.reason}
  </p>
{/if}

<style>
  .verdict {
    margin: 6px 0;
    padding: 4px 6px;
    font-size: 12px;
    border-left: 3px solid #5c4a32;
    background: #1f1a14;
  }
  .label {
    display: block;
    font-weight: 600;
    font-size: 11px;
  }
  .upgrade { border-color: #6ac86a; }
  .upgrade .label { color: #6ac86a; }
  .useful { border-color: #c8c86a; }
  .useful .label { color: #c8c86a; }
  .crafting_base { border-color: #6aa8c8; }
  .crafting_base .label { color: #6aa8c8; }
  .not_useful .label { color: #9a9080; }
</style>
