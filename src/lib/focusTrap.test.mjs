// `npm test`: the consent screen is a real modal (focusTrap.ts): Tab cycles inside it and the
// overlay behind it is inert while it shows.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { inertSiblings, nextFocus } from "./focusTrap.ts";

test("Tab wraps from the last control to the first, Shift+Tab from the first to the last", () => {
  const items = ["accept", "choose", "notNow", "terms", "privacy"];
  assert.equal(nextFocus(items, "privacy", false), "accept");
  assert.equal(nextFocus(items, "accept", true), "privacy");
  assert.equal(nextFocus(items, "choose", false), "notNow");
  assert.equal(nextFocus(items, "notNow", true), "choose");
});

test("from the dialog itself (or outside it) Tab enters at the first control", () => {
  const items = ["accept", "choose"];
  assert.equal(nextFocus(items, null, false), "accept");
  assert.equal(nextFocus(items, "header-button", false), "accept");
  assert.equal(nextFocus(items, null, true), "choose");
  assert.equal(nextFocus([], null, false), null);
});

test("everything beside the modal is inert while it shows, and gets its own state back", () => {
  const parent = { children: [] };
  const el = (inert = false) => ({ inert, parentElement: parent });
  const header = el();
  const tabs = el();
  const toast = el(true);
  const scrim = el();
  parent.children.push(header, tabs, toast, scrim);
  const restore = inertSiblings(scrim);
  assert.deepEqual([header.inert, tabs.inert, toast.inert, scrim.inert], [true, true, true, false]);
  restore();
  assert.deepEqual([header.inert, tabs.inert, toast.inert], [false, false, true]);
});

test("the consent screen uses the modal and sits beside the overlay's content", () => {
  const consent = readFileSync(new URL("./ConsentScreen.svelte", import.meta.url), "utf8");
  assert.match(consent, /class="scrim"[^>]*use:modal/);
  const app = readFileSync(new URL("../App.svelte", import.meta.url), "utf8");
  // A direct child of <main>, so its siblings are the header, tabs and content.
  const main = app.slice(app.indexOf("<main"), app.indexOf("</main>"));
  assert.match(main, /<ConsentScreen \/>\s*$/);
});
