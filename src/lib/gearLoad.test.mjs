// `npm test`: the Character tab never waits forever on `get_gear` (complaint 2026-12-12, R-UI-002
// spirit): the read is bounded like Resumo and Melhorias (bounded.ts), and a failure shows an
// error with "Try again" instead of "Loading…".
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { READ_TIMEOUT_MS, settleWithin } from "./bounded.ts";

const read = (f) => readFileSync(new URL(f, import.meta.url), "utf8");

test("get_gear is read within the time limit", () => {
  const src = read("./gear.svelte.ts");
  const body = src.slice(src.indexOf("export async function refreshGear"));
  assert.match(body, /settleWithin\(invoke<GearInfo>\("get_gear"\), READ_TIMEOUT_MS\)/);
  assert.match(body, /if \(!gear\.info\) gear\.failed = r\.reason;/);
});

test("a get_gear that never answers ends in a timeout the tab can show", async () => {
  assert.ok(READ_TIMEOUT_MS <= 30_000);
  assert.deepEqual(await settleWithin(new Promise(() => {}), 20), { ok: false, reason: "timeout" });
});

test("the Character tab shows the failure with Try again before Loading", () => {
  const tab = read("./tabs/CharacterTab.svelte");
  const failed = tab.indexOf("{#if !gear.info && gear.failed}");
  const loading = tab.indexOf('t("common.loading")');
  assert.ok(failed >= 0 && failed < loading, "the failure branch comes before Loading…");
  assert.match(tab, /onclick=\{\(\) => void refreshGear\(\)\}/);
});
