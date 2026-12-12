<script lang="ts">
  // The on/off switch of an Ajustes row (change overlay-ia-personagem-hub, chunk C): a native
  // checkbox with role="switch", 52×30, focusable and keyboard-operable like any checkbox.
  let {
    checked,
    disabled = false,
    label,
    id,
    describedby,
    onchange,
  }: {
    checked: boolean;
    disabled?: boolean;
    /** Only when no <label for> names it. */
    label?: string;
    id?: string;
    describedby?: string;
    onchange: (on: boolean) => void;
  } = $props();
</script>

<input
  class="switch"
  type="checkbox"
  role="switch"
  {id}
  {checked}
  {disabled}
  aria-label={label}
  aria-describedby={describedby}
  onchange={(e) => onchange(e.currentTarget.checked)}
/>

<style>
  .switch {
    appearance: none;
    position: relative;
    flex: none;
    width: 52px;
    height: 30px;
    margin: 0;
    background: var(--surface-sunken);
    border: 1px solid var(--line-strong);
    border-radius: 15px;
    cursor: pointer;
    transition: background var(--dur) ease;
  }
  .switch::after {
    content: "";
    position: absolute;
    top: 3px;
    left: 3px;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    background: var(--text-2);
    transition: transform var(--dur) ease;
  }
  .switch:checked {
    background: var(--btn-bg);
    border-color: var(--primary);
  }
  .switch:checked::after {
    transform: translateX(22px);
    background: var(--btn-ink);
  }
  .switch:disabled {
    cursor: default;
    opacity: 0.5;
  }
  .switch:focus-visible {
    outline: 2px solid var(--primary-strong);
    outline-offset: 2px;
  }
</style>
