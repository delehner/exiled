<script lang="ts">
  // Ajustes › Sobre (change overlay-ia-personagem-hub, chunk C): the version with "Verificar
  // atualizações" (UpdateCheck; installing stays in the update banner) and the support page.
  import { invoke } from "@tauri-apps/api/core";
  import { t } from "../i18n/index.svelte";
  import UpdateCheck from "../UpdateCheck.svelte";
  import LucideIcon from "../ui/LucideIcon.svelte";

  const openSupportPage = () => invoke("open_support_page").catch(() => {});
</script>

<UpdateCheck />
<button type="button" class="x-chip support" onclick={openSupportPage}>
  <LucideIcon name="external-link" size={18} />{t("settings.support")}
</button>

<style>
  .support {
    min-height: var(--tap);
    margin-top: var(--gap-4);
  }
</style>
