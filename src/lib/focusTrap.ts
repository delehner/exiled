// A modal screen keeps the keyboard (the consent screen, change one-click-consent): while it
// shows, everything else in its parent is `inert` (no focus, no click, hidden from screen
// readers) and Tab / Shift+Tab cycle inside it. Pure DOM helpers, tested in focusTrap.test.mjs.

const FOCUSABLE = 'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

/** The element Tab (or Shift+Tab with `back`) moves to among `items`, from `current`: it wraps
 * at both ends, and from outside the list it enters at the first (or last). */
export function nextFocus<T>(items: T[], current: T | null, back: boolean): T | null {
  if (items.length === 0) return null;
  const at = current === null ? -1 : items.indexOf(current);
  if (at < 0) return back ? items[items.length - 1] : items[0];
  return items[(at + (back ? items.length - 1 : 1)) % items.length];
}

/** Makes every sibling of `node` inert while it is mounted; each gets its own state back after. */
export function inertSiblings(node: Element): () => void {
  const touched: { el: Element & { inert: boolean }; was: boolean }[] = [];
  for (const el of Array.from(node.parentElement?.children ?? [])) {
    if (el === node) continue;
    const sibling = el as Element & { inert: boolean };
    touched.push({ el: sibling, was: sibling.inert });
    sibling.inert = true;
  }
  return () => {
    for (const { el, was } of touched) el.inert = was;
  };
}

/** Svelte action for a modal: its siblings inert, and Tab trapped inside `node`. */
export function modal(node: HTMLElement) {
  const restore = inertSiblings(node);
  const onKey = (e: KeyboardEvent) => {
    if (e.key !== "Tab") return;
    const items = Array.from(node.querySelectorAll<HTMLElement>(FOCUSABLE));
    const current = document.activeElement instanceof HTMLElement && items.includes(document.activeElement) ? document.activeElement : null;
    const next = nextFocus(items, current, e.shiftKey);
    e.preventDefault();
    next?.focus();
  };
  node.addEventListener("keydown", onKey);
  return {
    destroy() {
      node.removeEventListener("keydown", onKey);
      restore();
    },
  };
}
