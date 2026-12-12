// `npm test`: Personagem › Resumo never waits forever (summaryLoad.ts).
import { test } from "node:test";
import assert from "node:assert/strict";
import { NEXT_UPGRADE_TIMEOUT_MS, SUMMARY_TIMEOUT_MS, settleWithin } from "./summaryLoad.ts";

test("an answer in time is the value", async () => {
  assert.deepEqual(await settleWithin(Promise.resolve(42), 50), { ok: true, value: 42 });
});

test("an error is reported, never thrown", async () => {
  const boom = new Error("boom");
  assert.deepEqual(await settleWithin(Promise.reject(boom), 50), { ok: false, reason: "error", error: boom });
});

test("a call that never answers ends in a timeout", async () => {
  const started = Date.now();
  const r = await settleWithin(new Promise(() => {}), 30);
  assert.deepEqual(r, { ok: false, reason: "timeout" });
  assert.ok(Date.now() - started < 1_000);
});

test("a late answer after the timeout is dropped", async () => {
  let answer;
  const late = new Promise((resolve) => (answer = resolve));
  const r = await settleWithin(late, 10);
  answer("late");
  await late;
  assert.deepEqual(r, { ok: false, reason: "timeout" });
});

test("the limits leave the screen and the upgrades report a bounded wait", () => {
  assert.ok(SUMMARY_TIMEOUT_MS > 0 && SUMMARY_TIMEOUT_MS <= 30_000);
  assert.ok(NEXT_UPGRADE_TIMEOUT_MS >= SUMMARY_TIMEOUT_MS && NEXT_UPGRADE_TIMEOUT_MS <= 120_000);
});
