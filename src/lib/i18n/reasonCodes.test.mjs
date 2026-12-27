// `npm test`: backend reasons that come as English text without a code are shown in the player's
// language (R-UI-003): every `pricing::Error` text and the build cost's fixed reasons map to an
// `error.<code>` key that exists in the catalogs.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { reasonCode } from "./reasonCodes.ts";
import { en } from "./locales/en.ts";

const rust = (path) => readFileSync(new URL(`../../../${path}`, import.meta.url), "utf8");

/** `#[error("...")]` texts of `pricing::Error`, with `{0}`/`{name}` filled with a sample. */
function pricingErrors() {
  const src = rust("crates/pricing/src/lib.rs");
  const out = [];
  for (const m of src.matchAll(/#\[error\(\s*"((?:[^"\\]|\\.)*)"\s*\)\]\s*(\w+)/g)) {
    if (m[1] === "{0}") continue; // `Unit`: the text is already the detail.
    out.push([m[2], m[1].replace(/\\"/g, '"').replace(/\{\w+\}/g, "12")]);
  }
  return out;
}

test("every pricing error text has a catalog code", () => {
  const errors = pricingErrors();
  assert.ok(errors.length >= 15, `found ${errors.length} error texts`);
  for (const [variant, text] of errors) {
    const code = reasonCode(text);
    assert.ok(code, `${variant}: "${text}" has no code`);
    assert.ok(`error.${code.code}` in en, `${variant}: error.${code.code} is not in the catalog`);
  }
});

test("the build cost's fixed reasons and the item view's no-price text have codes", () => {
  const src = rust("crates/pricing/src/build_cost.rs");
  for (const text of ["No price data for this item yet", "poe2scout is unavailable", "not priced"]) {
    assert.ok(src.includes(`"${text}"`), `build_cost.rs still says "${text}"`);
    const code = reasonCode(text);
    assert.ok(code && `error.${code.code}` in en, text);
  }
  assert.ok(rust("src-tauri/src/lib.rs").includes('"No price data for this item yet"'));
});

test("params come out of the text", () => {
  assert.deepEqual(reasonCode("trade rate limit reached; try again in 12s"), { code: "rate_limited", params: { wait: "12" } });
  assert.deepEqual(reasonCode("the trade API refused the request (HTTP 403)"), { code: "refused", params: { status: "403" } });
  assert.equal(reasonCode("something new"), null);
});

test("a failed build cost tier and the craft amounts go through t()", () => {
  const panel = readFileSync(new URL("../BuildCostPanel.svelte", import.meta.url), "utf8");
  assert.match(panel, /case "failed":\s*return reasonText\(o\.reason\);/);
  const craft = readFileSync(new URL("../CraftPanel.svelte", import.meta.url), "utf8");
  assert.doesNotMatch(craft, /`[^`]*\} div`/, "no literal div in a template string");
  assert.match(craft, /t\("craft\.money\.div"/);
});
