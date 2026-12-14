// `npm test`: every mini HUD window is declared, allowed and mounted like the first one
// (change independent-overlay-windows), so a new window can never come up without the HUD
// page, its capability or its settings.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { HUD_WINDOWS, HUD_WINDOW_OF, pageOf } from "./hudWindows.ts";

const root = new URL("../../", import.meta.url);
const conf = JSON.parse(readFileSync(new URL("src-tauri/tauri.conf.json", root), "utf8"));
const caps = JSON.parse(readFileSync(new URL("src-tauri/capabilities/hud.json", root), "utf8"));
const hudRs = readFileSync(new URL("src-tauri/src/hud.rs", root), "utf8");

test("the HUD windows are Rust's surfaces", () => {
  const rust = [...hudRs.matchAll(/Self::\w+ => "(hud[\w-]*)"/g)].map((m) => m[1]);
  assert.deepEqual([...rust].sort(), [...HUD_WINDOWS].sort());
});

test("each HUD window is declared like the first one", () => {
  const windows = conf.app.windows;
  const first = windows.find((w) => w.label === "hud");
  assert.ok(first);
  const same = ({ label, title, width, height, ...rest }) => rest;
  for (const label of HUD_WINDOWS) {
    const w = windows.find((x) => x.label === label);
    assert.ok(w, `${label} is in tauri.conf.json`);
    assert.deepEqual(same(w), same(first), `${label} has the HUD's window settings`);
    assert.equal(w.focusable, false);
    assert.equal(w.transparent, true);
  }
});

test("each HUD window has the HUD's capability and page", () => {
  assert.deepEqual([...caps.windows].sort(), [...HUD_WINDOWS].sort());
  for (const label of HUD_WINDOWS) assert.equal(pageOf(label), "hud");
  assert.equal(pageOf("overlay"), "overlay");
  assert.equal(pageOf("launcher"), "launcher");
  assert.equal(HUD_WINDOW_OF.inventory, HUD_WINDOW_OF.calibrate);
});
