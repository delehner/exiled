// `npm test`: static guards for 1.0.2 fixes in the Windows shell (`src-tauri/`), which Linux CI
// cannot build or run. Each reads the code that keeps a rule.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const read = (f) => readFileSync(new URL(`../${f}`, import.meta.url), "utf8");
const fnBody = (src, sig) => {
  const at = src.indexOf(sig);
  assert.ok(at >= 0, `${sig} not found`);
  return src.slice(at, src.indexOf("\n}\n", at));
};

// R-INV-008: F10 off while only equipped icons are on screen hides them at once.
test("a draw with nothing left hides the icons window", () => {
  const draw = fnBody(read("src-tauri/src/inventory.rs"), "fn draw(app: &AppHandle) -> Drawn {");
  const empty = draw.slice(draw.indexOf("if icons.is_empty() {"));
  const ret = empty.indexOf("return Drawn::Nothing;");
  const hide = empty.indexOf("hud::hide(app, Surface::Icons)");
  assert.ok(hide >= 0 && hide < ret, "the icons window is hidden before returning Nothing");
});

// R-INV-004 (test37): a draw that checked the panel before a close came in never leaves the
// icons over the closed panel: draw looks at the panel before reading the game window and
// again after the show, and hides them when it no longer shows them.
test("the icons are never drawn over a panel that stopped showing them", () => {
  const draw = fnBody(read("src-tauri/src/inventory.rs"), "fn draw(app: &AppHandle) -> Drawn {");
  const before = draw.indexOf("if !lock(&inv.panel).shows() {");
  const client = draw.indexOf("game::client_rect()");
  const show = draw.indexOf("hud::show_icons(");
  const after = draw.indexOf("if !lock(&inv.panel).shows() {", show);
  assert.ok(before >= 0 && before < client, "the panel is checked before the draw");
  assert.ok(show >= 0 && after > show, "the panel is checked again after the show");
  assert.match(draw.slice(after, after + 200), /hide_unless_shown_by_panel\(app, &inv\);/);
  const hide = fnBody(read("src-tauri/src/inventory.rs"), "fn hide_unless_shown_by_panel(");
  assert.match(hide, /hud::hide\(app, Surface::Icons\);/);
});

// R-INV-004 (test37): the panel poll that stops because the panel closed takes the icons
// with it, and keeps a dismissed panel watched for its X.
test("the panel poll hides the icons when the panel closes", () => {
  const poll = fnBody(read("src-tauri/src/inventory.rs"), "fn watch_panel(app: &AppHandle) {");
  const from = poll.indexOf("|| !lock(&inv.panel).is_open()");
  assert.ok(from >= 0, "the poll stops when the panel is not open");
  const stop = poll.slice(from, poll.indexOf("return;\n                }", from));
  assert.match(stop, /hud::hide\(&app, Surface::Icons\);/);
  assert.doesNotMatch(stop, /game::watch_clicks\(false\)/);
  assert.match(stop, /lock\(&inv\.panel\)\.watches_clicks\(\)/);
});

// R-INV-004 (test37): after a click off the panel only its X still matters, and the key that
// follows syncs the mouse hook (no poll runs for a dismissed panel).
test("a dismissed panel waits only for its X and the key stops its mouse hook", () => {
  const src = read("src-tauri/src/inventory.rs");
  const click = fnBody(src, "fn on_click(app: &AppHandle, x: f64, y: f64) {");
  const early = click.indexOf("if !lock(&inv.panel).is_open() && spot != ClickSpot::CloseButton {");
  assert.ok(early >= 0 && early < click.indexOf("on_own_window(app, x, y)"));
  const key = fnBody(src, "fn on_key(app: &AppHandle, key: KeyDown) {");
  const signal = key.indexOf("let change = lock(&inv.panel).signal(Signal::InventoryKey, now);");
  assert.match(key.slice(signal, signal + 300), /game::watch_clicks\(lock\(&inv\.panel\)\.watches_clicks\(\)\);/);
});

// R-INV-004 / R-INV-007: a key change leaves the panel unknown, never closed-by-guess.
test("a key change forgets the panel instead of guessing it closed", () => {
  const apply = fnBody(read("src-tauri/src/inventory.rs"), "pub fn apply(app: &AppHandle) {");
  const change = apply.slice(apply.indexOf("if previous.is_some() && key.is_some() && previous != key {"));
  assert.match(change.slice(0, 400), /lock\(&inv\.panel\)\.forget\(\);/);
});

// R-POL-007: a show during a gear capture keeps the overlay non-focusable, so a click on
// Skip or Back never takes the focus from the game.
test("show_without_focus gives the previous focusable state back", () => {
  const show = fnBody(read("src-tauri/src/overlay.rs"), "pub fn show_without_focus<");
  assert.match(show, /let focusable = is_focusable\(window\);/);
  assert.match(show, /if focusable \{\s*let _ = window\.set_focusable\(true\);\s*\}/);
  assert.doesNotMatch(show.replace(/if focusable \{[^}]*\}/, ""), /set_focusable\(true\)/);
});

// R-F2-005: an item whose mods all fail to match still gets an editable search.
test("no matching mods still offers the editable search", () => {
  const built = fnBody(read("src-tauri/src/lib.rs"), "fn search_was_built(");
  assert.doesNotMatch(built, /NoMatchingMods/);
  const trade = read("crates/pricing/src/trade/mod.rs");
  assert.match(fnBody(trade, "    fn editable_search(&self"), /editable_item_search\(/);
});

// B3 (1.0.2 QA): a press behind the trade rate limit waits and says so in every window.
test("the trade wait reaches the item view and the badge", () => {
  assert.match(read("src-tauri/src/league.rs"), /state\.pricer\.on_trade_wait\(move \|secs\| \{\s*let _ = to\.emit\("trade-wait", secs\);/);
  assert.match(read("src/Hud.svelte"), /listen<number>\("trade-wait"/);
  assert.match(read("src/lib/ItemHub.svelte"), /listen<number>\("trade-wait"/);
  // Every F2 still checks the price (R-F2-001): nothing skips the search for equipment.
  const lib = read("crates/pricing/src/lib.rs");
  assert.match(lib, /\.queued\(Box::pin\(self\.rare_quote\(RareSearch::Item\(item\), options\)\)\)/);
});

// B3: a trade quote answered again from the item results shows its age.
test("a cached trade quote shows its age", () => {
  assert.match(read("src/lib/PriceHero.svelte"), /\{#if \(ninja \|\| trade\) && minutes !== null\}\{" · "\}\{t\("quote\.ago", \{ minutes \}\)\}/);
});
