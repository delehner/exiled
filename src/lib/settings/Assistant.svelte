<script lang="ts">
  // Ajustes › IA (change overlay-ia-personagem-hub, chunk C): the assistant's key, model and
  // opt-ins (AssistantSettings: BYOK in the OS keyring, every opt-in off by default, ADR 0009).
  import AssistantSettings from "../AssistantSettings.svelte";
  import type { SectionProps } from "./sections";

  let { settings, loaded, save }: SectionProps = $props();
</script>

<div class="assistant"><AssistantSettings {settings} {loaded} {save} /></div>

<style>
  .assistant {
    font-size: var(--fs-body);
  }
</style>
