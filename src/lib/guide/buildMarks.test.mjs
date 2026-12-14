// `npm test`: the Guide tab's build-level marks are per character and survive a reinstall
// (R-GUI-003): kept by the backend in the config folder (`get_build_guide_marks`,
// crates/guide/src/build_marks.rs), never written to the WebView's localStorage again; the
// pre-1.0.2 localStorage marks move once to the active character.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const read = (f) => readFileSync(new URL(f, import.meta.url), "utf8");

test("the Guide tab reads and saves its marks through the backend, per character", () => {
  const panel = read("../GuidePanel.svelte");
  assert.match(panel, /invoke<Marks \| null>\("get_build_guide_marks"/);
  assert.match(panel, /invoke<string\[\]>\("set_build_guide_marks", \{ character, build: key/);
  assert.doesNotMatch(panel, /localStorage\.setItem/, "marks are never written to the WebView again");
});

test("the pre-1.0.2 marks are adopted by the active character, then leave the WebView", () => {
  const panel = read("../GuidePanel.svelte");
  const load = panel.slice(panel.indexOf("async function loadDone"));
  assert.match(load, /writeMarks\(stored\.character, key, legacy, true\)/);
  assert.match(load, /localStorage\.removeItem\(key\)/);
});

test("the commands are registered and allowed", () => {
  const lib = read("../../../src-tauri/src/lib.rs");
  const acl = read("../../../src-tauri/permissions/overlay.toml");
  for (const c of ["get_build_guide_marks", "set_build_guide_marks"]) {
    assert.ok(lib.includes(`guide::${c},`), c);
    assert.ok(acl.includes(`"allow-${c.replaceAll("_", "-")}"`), c);
  }
  // Keyed by league + name, like the overlay's characterKey.
  assert.match(read("../../../src-tauri/src/guide.rs"), /format!\(\s*"\{\}\\u\{0\}\{\}",\s*key\.league\.unwrap_or_default\(\),\s*key\.name\s*\)/);
});
