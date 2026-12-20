// `npm test`: the views never wait forever for the backend (bounded.ts).
import { test } from "node:test";
import assert from "node:assert/strict";
import { READ_TIMEOUT_MS, UPGRADES_TIMEOUT_MS, settleWithin } from "./bounded.ts";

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

test("the limits leave the reads and the upgrades report a bounded wait", () => {
  assert.ok(READ_TIMEOUT_MS > 0 && READ_TIMEOUT_MS <= 30_000);
  assert.ok(UPGRADES_TIMEOUT_MS >= READ_TIMEOUT_MS && UPGRADES_TIMEOUT_MS <= 120_000);
});
