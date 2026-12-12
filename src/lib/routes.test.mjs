// The 5-tab routes (change overlay-ia-personagem-hub): old routes map into Personagem, sub-screens
// keep the tab they came from, telemetry keeps its view names.
import { test } from "node:test";
import assert from "node:assert/strict";
import { activeTab, characterTab, isSubScreen, normalize, telemetryView } from "./routes.ts";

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
