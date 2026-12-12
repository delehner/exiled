// The 5-tab routes (change overlay-ia-personagem-hub): old routes map into Personagem, sub-screens
// keep the tab they came from, telemetry keeps its view names.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { activeTab, characterTab, isSubScreen, normalize, routeForCheck, telemetryView } from "./routes.ts";

test("old tab-bar routes land in Personagem", () => {
  assert.deepEqual(normalize({ view: "build" }), { view: "character", tab: "build" });
  assert.deepEqual(normalize({ view: "upgrades" }), { view: "character", tab: "upgrades" });
  assert.deepEqual(normalize({ view: "upgrades", slot: "Ring 1", compare: { kind: "last_checked" } }), {
    view: "character",
    tab: "upgrades",
    slot: "Ring 1",
    compare: { kind: "last_checked" },
  });
  assert.deepEqual(normalize({ view: "guide" }), { view: "guide" });
  // One route per screen, so the back stack has no duplicates.
  assert.deepEqual(normalize({ view: "character" }), { view: "character", tab: "summary" });
});

test("Personagem opens at Resumo", () => {
  assert.equal(characterTab({ view: "character" }), "summary");
  assert.equal(characterTab({ view: "character", tab: "gear" }), "gear");
});

test("a sub-screen keeps the tab it was opened from", () => {
  assert.ok(isSubScreen("craft") && isSubScreen("agent") && isSubScreen("filter"));
  assert.ok(!isSubScreen("price"));
  assert.equal(activeTab({ route: { view: "wealth" }, history: [] }), "wealth");
  assert.equal(activeTab({ route: { view: "craft" }, history: [{ view: "price" }] }), "price");
  assert.equal(
    activeTab({ route: { view: "craft" }, history: [{ view: "character", tab: "upgrades" }, { view: "filter" }] }),
    "character",
  );
  assert.equal(activeTab({ route: { view: "agent" }, history: [] }), "price");
  assert.equal(activeTab({ route: { view: "filter" }, history: [] }), "character");
});

test("telemetry keeps the view names it knows", () => {
  assert.equal(telemetryView({ view: "character" }), "build");
  assert.equal(telemetryView({ view: "character", tab: "gear" }), "build");
  assert.equal(telemetryView({ view: "character", tab: "upgrades" }), "upgrades");
  assert.equal(telemetryView({ view: "settings", section: "hotkeys" }), "settings");
});

// Change f2-item-overview: F2 always lands on the item view (Preço); craft is its "Craftar" action.
test("an F2 press lands on the item view in Preço, never on craft", () => {
  const route = routeForCheck();
  assert.deepEqual(route, { view: "price" });
  assert.equal(isSubScreen(route.view), false);
  assert.equal(activeTab({ route, history: [] }), "price");
});

test("craft opened from the item view keeps Preço lit", () => {
  const item = routeForCheck();
  const craft = { view: "craft", target: { kind: "last_checked" } };
  assert.equal(activeTab({ route: craft, history: [item] }), "price");
});

test("the press handler opens no other view and no setting opens craft on the press", () => {
  // A Windows checkout may have CRLF line endings: normalize before slicing by "\n".
  const app = readFileSync(new URL("../App.svelte", import.meta.url), "utf8").replace(/\r\n/g, "\n");
  const start = app.indexOf("function onCheck(");
  const body = app.slice(start, app.indexOf("\n  }\n", start));
  assert.ok(start > 0 && body.includes("showPriceCheck()"), "onCheck shows the item view");
  assert.doesNotMatch(body, /navigate\(/, "onCheck must not navigate anywhere else");
  const hotkeys = readFileSync(new URL("./settings/Hotkeys.svelte", import.meta.url), "utf8");
  assert.doesNotMatch(hotkeys, /open_craft|hotkeyActions\.craft/);
});
