<script lang="ts">
  import { t } from "./i18n/index.svelte";
  // The telemetry terms screen (issue #68). Shown every time telemetry is turned on.
  // Changing what is collected means a new `domain::telemetry::TERMS_VERSION` and new text
  // here; the same text is in docs/telemetry.md and on the site's privacy page.

  interface Props {
    version: number;
    busy?: boolean;
    onaccept: () => void;
    ondecline: () => void;
  }

  let { version, busy = false, onaccept, ondecline }: Props = $props();
</script>

<div class="terms" role="dialog" aria-modal="false" aria-labelledby="telemetry-terms-title">
  <h3 id="telemetry-terms-title">{t("terms.title", { version })}</h3>

  <h4>{t("terms.collected")}</h4>
  <ul>
    <li>{t("terms.collected.items")}</li>
    <li>{t("terms.collected.changes")}</li>
    <li>{t("terms.collected.install")}</li>
  </ul>

  <h4>{t("terms.never")}</h4>
  <p>{t("terms.never.text")}</p>

  <h4>{t("terms.why")}</h4>
  <p>{t("terms.why.text")}</p>

  <h4>{t("terms.where")}</h4>
  <p>{t("terms.where.text")}</p>

  <h4>{t("terms.off")}</h4>
  <p>{t("terms.off.text")}</p>

  <h4>{t("terms.without")}</h4>
  <p>{t("terms.without.text")}</p>

  <div class="actions">
    <button class="accept" disabled={busy} onclick={onaccept}>{t("terms.accept")}</button>
    <button disabled={busy} onclick={ondecline}>{t("terms.decline")}</button>
  </div>
</div>

<style>
  .terms {
    margin: 6px 0;
    padding: 8px 10px;
    max-height: 60vh;
    overflow-y: auto;
    color: var(--text);
    background: var(--surface);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    font-size: var(--fs-sm);
    user-select: text;
  }
  p,
  ul {
    margin: 0;
  }
  ul {
    padding-left: 16px;
  }
  .actions {
    display: flex;
    gap: 8px;
    margin-top: 10px;
  }
  .accept {
    color: var(--accent);
  }
</style>
