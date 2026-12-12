<script lang="ts">
  import type { HTMLInputAttributes } from "svelte/elements";
  import { i18n, t } from "../i18n/index.svelte";
  import { clamp, commit, decimalSeparator, format, parse, pasteInto, sanitize } from "../numberInput";

  // Every numeric input of the overlay (change inputs-monkey-hideout): a text field that only
  // ever holds digits, one decimal separator where `decimals` allows it (typed as "." or ",",
  // shown as the locale's: while typing the first "." or "," is the decimal point in any locale,
  // a paste guesses only when it is unambiguous) and a minus where `min` is negative. Typing, paste, drop and IME
  // all go through `sanitize`, so letters, emoji or "1e309" never land in it. `value` is
  // always a finite number in [min, max] or null: NaN never leaves this component. On blur or
  // Enter the text is rewritten from the value; an empty field becomes null, 0 or the previous
  // value (`empty`). `oncommit` runs then, with the committed value. A value from the parent
  // outside the range is clamped with a hint on the field (its tooltip), never silently.
  let {
    value = $bindable(null),
    min,
    max,
    decimals = 0,
    empty = "null",
    oncommit,
    class: cls = "",
    ...rest
  }: {
    value?: number | null;
    min?: number;
    max?: number;
    decimals?: number;
    /** What an empty field commits to. */
    empty?: "null" | "zero" | "previous";
    oncommit?: (value: number | null) => void;
    class?: string;
  } & Omit<HTMLInputAttributes, "value" | "type" | "inputmode" | "class" | "min" | "max"> = $props();

  const rules = $derived({ min, max, decimals });
  const sep = $derived(decimalSeparator(i18n.locale));
  let text = $state("");
  /** The last value this field committed, for `empty: "previous"`. */
  let previous: number | null = null;
  let editing = false;
  /** Typed since the last commit: `oncommit` runs once per edit (not on Enter and blur both). */
  let dirty = false;
  /** The last invalid value replaced, so a parent setter that writes it back cannot loop. */
  let replaced: unknown = undefined;
  /** A parent value outside [min, max] that was clamped: shown as a hint until the next edit. */
  let clampedFrom = $state<number | null>(null);
  /** A paste into a whole-number field whose separator was read (grouping or a cut fraction). */
  let pastedFrom = $state<string | null>(null);
  const noteId = $props.id();
  const notice = $derived(
    clampedFrom !== null
      ? t("number.clamped", { from: String(clampedFrom), to: format(value, rules, sep) })
      : pastedFrom !== null
        ? t("number.pasted", { from: pastedFrom, to: format(value, rules, sep) })
        : null,
  );

  // A value set from outside (a reset, a loaded setting) shows in the field; a value that is
  // not a finite number in range is replaced at once, so the parent never keeps NaN.
  $effect(() => {
    const v = value;
    const safe = clamp(v, rules);
    if (v !== safe && v !== undefined && !Object.is(v, replaced)) {
      replaced = v;
      const outside = typeof v === "number" && Number.isFinite(v) && ((min !== undefined && v < min) || (max !== undefined && v > max));
      clampedFrom = outside ? v : null;
      value = safe;
      return;
    }
    if (editing) return;
    text = format(safe, rules, sep);
    previous = safe;
  });

  function onbeforeinput(e: InputEvent) {
    // Typed or pasted text with nothing numeric in it is refused before it lands; IME
    // composition cannot be cancelled here and is cleaned on `input`.
    if (e.isComposing || e.inputType === "insertCompositionText") return;
    const type = e.inputType;
    if (type === "insertFromPaste" || type === "insertFromDrop" || type === "insertFromPasteAsQuotation") {
      // Read the pasted piece on its own (paste rules), then the whole field (typing rules),
      // so a pasted separator never joins the digits around it into one number.
      const el = e.currentTarget as HTMLInputElement;
      const pasted = e.dataTransfer?.getData("text/plain") ?? e.data ?? "";
      e.preventDefault();
      const start = el.selectionStart ?? el.value.length;
      const end = el.selectionEnd ?? start;
      const next = pasteInto(el.value, start, end, pasted, rules, sep);
      el.value = next.text;
      el.setSelectionRange(next.caret, next.caret);
      update(next.text);
      pastedFrom = next.notice ? pasted.trim().slice(0, 30) : null;
      return;
    }
    const data = e.data ?? e.dataTransfer?.getData("text/plain") ?? null;
    if (data !== null && data !== "" && sanitize(data, { ...rules, min: -1 }, sep) === "" && !/^\s+$/.test(data)) e.preventDefault();
  }

  function oninput(e: Event) {
    const el = e.currentTarget as HTMLInputElement;
    if ((e as InputEvent).isComposing) return;
    const clean = sanitize(el.value, rules, sep, "type");
    if (clean !== el.value) {
      const caret = Math.max(0, (el.selectionStart ?? clean.length) - (el.value.length - clean.length));
      el.value = clean;
      el.setSelectionRange(caret, caret);
    }
    pastedFrom = null;
    update(clean);
  }

  /** The field's text changed (typed, pasted or composed) to `clean`. */
  function update(clean: string) {
    editing = true;
    dirty = true;
    clampedFrom = null;
    text = clean;
    // Live value while typing, only when it is already a number in range (so typing "1" in a
    // field whose minimum is 10 does not jump), never NaN.
    const n = parse(clean);
    if (n !== null && clamp(n, rules) === n) value = n;
    else if (n === null && empty === "null") value = null;
  }

  function oncompositionend(e: CompositionEvent) {
    oninput(e);
  }

  function done() {
    editing = false;
    const v = commit(text, rules, empty, previous);
    text = format(v, rules, sep);
    previous = v;
    value = v;
    if (dirty) {
      dirty = false;
      oncommit?.(v);
    }
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Enter" && !e.isComposing) done();
  }
</script>

<input
  {...rest}
  class="num {cls}"
  class:noted={notice !== null}
  title={notice ?? rest.title}
  aria-describedby={notice !== null ? [rest["aria-describedby"], noteId].filter(Boolean).join(" ") : rest["aria-describedby"]}
  data-value={value ?? ""}
  type="text"
  inputmode={decimals > 0 ? "decimal" : "numeric"}
  autocomplete="off"
  spellcheck="false"
  value={text}
  {onbeforeinput}
  {oninput}
  {oncompositionend}
  onblur={done}
  {onkeydown}
/>
{#if notice !== null}<span id={noteId} class="sr" role="status">{notice}</span>{/if}

<style>
  /* v2 field: body text, a full tap target (change overlay-ia-personagem-hub). */
  .num {
    min-height: var(--tap);
    font-size: var(--fs-body);
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: -1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  .noted {
    border-color: var(--caution) !important;
    border-style: dashed !important;
  }
</style>
