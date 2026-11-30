<script lang="ts">
  // A view whose panel is not built yet. Each feature issue replaces its placeholder in
  // App.svelte with the panel; the route (and the context it carries) already works.
  let { title, detail = null }: { title: string; detail?: string | null } = $props();
</script>

<section class="placeholder" aria-labelledby="placeholder-title">
  <h2 id="placeholder-title">{title}</h2>
  {#if detail}<p class="detail">{detail}</p>{/if}
  <p class="muted">Coming soon.</p>
</section>

<style>
  .placeholder {
    margin-bottom: 8px;
  }
  h2 {
    margin: 0 0 6px;
    font-size: 13px;
    color: #c8a46a;
  }
  .detail {
    margin: 4px 0;
    font-size: 12px;
  }
  .muted {
    margin: 4px 0;
    font-size: 11px;
    color: #9a9080;
  }
</style>
