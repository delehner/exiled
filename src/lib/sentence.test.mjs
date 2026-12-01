import { test } from "node:test";
import assert from "node:assert/strict";
import { withoutFinalStop } from "./sentence.ts";
import { en } from "./i18n/locales/en.ts";
import { ptBR } from "./i18n/locales/pt-BR.ts";
import { ja } from "./i18n/locales/ja.ts";

test("the closing stop is dropped once", () => {
  assert.equal(withoutFinalStop("try again in a few minutes."), "try again in a few minutes");
  assert.equal(withoutFinalStop("try again in a few minutes"), "try again in a few minutes");
  assert.equal(withoutFinalStop("数分後にもう一度お試しください。"), "数分後にもう一度お試しください");
});

test("Stopped messages never double the full stop", () => {
  for (const catalog of [en, ptBR, ja]) {
    const text = catalog["cost.stopped"].replace("{reason}", withoutFinalStop(catalog["error.trade_unavailable"]));
    assert.ok(!/[.。]{2}/u.test(text), text);
  }
});
