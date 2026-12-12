<script lang="ts">
  // Tab Ajustes (change overlay-ia-personagem-hub; chunk C). Step 0 stub: the CURRENT
  // SettingsPanel; `onchange` hands every saved settings object to the shell (hotkey hints,
  // price view). The route's `section` is for the sectioned screen chunk C builds.
  import SettingsPanel from "../SettingsPanel.svelte";
  import type { Settings } from "../types";

  let { onchange }: { onchange: (s: Settings) => void } = $props();
</script>

<SettingsPanel {onchange} />
