// `npm test`: two quick settings saves never flicker an older answer over a newer change
// (latestOnly.ts, used by settingsSave.ts; the WealthStack and Ajustes saves).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { latestOnly } from "./latestOnly.ts";

function deferred() {
  let resolve, reject;
  const promise = new Promise((res, rej) => ((resolve = res), (reject = rej)));
  return { promise, resolve, reject };
}

test("the first of two quick saves never shows its answer", async () => {
  const a = deferred();
  const b = deferred();
  const calls = [a, b];
  const save = latestOnly(() => calls.shift().promise);
  const first = save();
  const second = save();
  a.resolve({ wealth_add_stacks: true, text_size_pct: 100 });
  b.resolve({ wealth_add_stacks: true, text_size_pct: 115 });
  assert.equal(await first, null);
  assert.deepEqual(await second, { wealth_add_stacks: true, text_size_pct: 115 });
});

test("a single save gets its answer", async () => {
  const save = latestOnly(async (x) => x * 2);
  assert.equal(await save(21), 42);
});

test("an older save's failure never rolls back a newer change; the latest's failure is thrown", async () => {
  const a = deferred();
  const b = deferred();
  const calls = [a, b];
  const save = latestOnly(() => calls.shift().promise);
  const first = save();
  const second = save();
  const warn = console.warn;
  console.warn = () => {};
  try {
    a.reject(new Error("disk full"));
    assert.equal(await first, null);
  } finally {
    console.warn = warn;
  }
  b.reject(new Error("still full"));
  await assert.rejects(second, /still full/);
});

test("every settings save caller skips a superseded (null) answer", () => {
  const read = (f) => readFileSync(new URL(f, import.meta.url), "utf8");
  assert.match(read("./settingsSave.ts"), /latestOnly\(saveQueued\)/);
  assert.match(read("./SettingsPanel.svelte"), /if \(saved === null\) return true;/);
  assert.match(read("./WealthStack.svelte"), /if \(saved !== null\) onsettings\(saved\)/);
  assert.match(read("../App.svelte"), /\(await saveSettings\(base, next\)\) \?\? settings/);
});
