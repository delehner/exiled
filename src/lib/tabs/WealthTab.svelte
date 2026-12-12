<script lang="ts">
  // Tab Riqueza (change overlay-ia-personagem-hub; chunk B). Step 0 stub: the CURRENT WealthPanel.
  import WealthPanel from "../WealthPanel.svelte";
  import { navigate } from "../nav.svelte";

  let { clickThrough }: { clickThrough: boolean } = $props();
</script>

<WealthPanel
  {clickThrough}
  onopenbuild={() => navigate({ view: "character", tab: "build" })}
  onopensettings={() => navigate({ view: "settings" })}
/>
