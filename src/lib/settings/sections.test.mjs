// Ajustes' sections (change overlay-ia-personagem-hub, chunk C).
import { test } from "node:test";
import assert from "node:assert/strict";
import { pick, RESET_KEYS, sameAs, SECTIONS, sectionOf } from "./sections.ts";

test("Geral first, six labelled sections", () => {
  assert.deepEqual(
    SECTIONS.map((s) => s.id),
    ["general", "hotkeys", "ingame", "privacy", "assistant", "about"],
  );
  assert.ok(SECTIONS.every((s) => s.icon && s.label));
  assert.equal(sectionOf(undefined), "general");
  assert.equal(sectionOf("bogus"), "general");
  assert.equal(sectionOf("hotkeys"), "hotkeys");
});

test("a reset never touches what reads or sends data", () => {
  const all = Object.values(RESET_KEYS).flat();
  for (const k of ["log_enabled", "log_path", "trade_enabled", "copy_item", "vendor_hotkey", "assistant_trade", "assistant_share_progress", "assistant_share_passives", "telemetry"]) {
    assert.ok(!all.includes(k), k);
  }
});

test("pick copies, sameAs compares by value", () => {
  const a = { hotkeys: { price_check: "F2" }, f2_opens: "mini", league: null };
  const p = pick(a, ["hotkeys", "f2_opens"]);
  assert.deepEqual(p, { hotkeys: { price_check: "F2" }, f2_opens: "mini" });
  assert.notEqual(p.hotkeys, a.hotkeys);
  assert.ok(sameAs(a, { ...a, hotkeys: { price_check: "F2" } }, ["hotkeys"]));
  assert.ok(!sameAs(a, { ...a, f2_opens: "overlay" }, ["f2_opens"]));
});
