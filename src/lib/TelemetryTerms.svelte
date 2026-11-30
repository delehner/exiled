<script lang="ts">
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
  <h3 id="telemetry-terms-title">Share anonymous item data (terms version {version})</h3>

  <h4>What is collected</h4>
  <ul>
    <li>
      For each normal, magic or rare item you price-check: item class, base type (not for magic items), item level,
      rarity, and for each explicit modifier its stat text with the numbers removed (for example "+# to maximum
      Life"), prefix or suffix and tier when the game shows them, and whether it is fractured.
    </li>
    <li>
      When you check the same item before and after using a currency on it: the modifiers added and removed and the
      currency exiled deduces from the change.
    </li>
    <li>A random installation id made when you accept, the app version and the league.</li>
  </ul>

  <h4>Never collected</h4>
  <p>
    Item names, modifier values, your account, character, chat, clipboard text and anything from the game log
    (Client.txt). Your IP address is not stored. Sharing adds no clipboard read, key press or trade search: it only uses
    the price checks you already do.
  </p>

  <h4>Why</h4>
  <p>
    To estimate how often each modifier rolls (crafting odds), from many players. The game does not show these weights.
    While sharing is on, exiled downloads the combined odds for your league.
  </p>

  <h4>Where it is kept</h4>
  <p>
    On our server on Amazon Web Services (United States), run by the exiled developer. What your installation sends
    is kept for up to 180 days, then deleted. Only combined numbers per league are published (each modifier counted
    across at least 3 installations), as a public file anyone can download.
  </p>

  <h4>Turning it off and deleting</h4>
  <p>
    Uncheck the box at any time: sending stops at once and anything not sent yet is discarded. Turning it back on shows
    these terms again. "Delete my shared data" in the settings deletes everything stored for your installation and
    forgets its id.
  </p>

  <h4>Without sharing</h4>
  <p>
    exiled uses only data on your computer: uniform odds, adjusted by what it learns from your own checks, which never
    leaves your computer.
  </p>

  <div class="actions">
    <button class="accept" disabled={busy} onclick={onaccept}>I accept, turn on sharing</button>
    <button disabled={busy} onclick={ondecline}>No thanks</button>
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
  h3 {
    margin: 0 0 6px;
    font-size: var(--fs-md);
    color: var(--accent);
  }
  h4 {
    margin: 8px 0 2px;
    font-size: var(--fs-sm);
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
  button {
    padding: 2px 8px;
    font: inherit;
    color: var(--text);
    background: var(--chip-bg);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius);
    cursor: pointer;
  }
  .accept {
    color: var(--accent);
  }
</style>
