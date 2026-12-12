<script lang="ts">
  // Tab Ajustes (change overlay-ia-personagem-hub; chunk C): SettingsPanel, its six sections
  // tied to the route's `section`; `onchange` hands every saved settings object to the shell
  // (hotkey hints, price view).
  import SettingsPanel from "../SettingsPanel.svelte";
  import type { Settings } from "../types";

  let { onchange }: { onchange: (s: Settings) => void } = $props();
</script>

<SettingsPanel {onchange} />
