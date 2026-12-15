// `npm test`: when the one-click consent screen shows (consent.ts, change one-click-consent).
import { test } from "node:test";
import assert from "node:assert/strict";
import { consentWanted } from "./consent.ts";

test("first run with telemetry off: asked", () => {
  assert.equal(consentWanted("off", false), true);
});

test("answered once (accept or not now): not asked again while off", () => {
  assert.equal(consentWanted("off", true), false);
});

test("terms changed under an old consent: asked again, even after an answer", () => {
  assert.equal(consentWanted("needs_consent", true), true);
  assert.equal(consentWanted("needs_consent", false), true);
});

test("never while on, nor before the status is known", () => {
  assert.equal(consentWanted("on", false), false);
  assert.equal(consentWanted(null, false), false);
});
