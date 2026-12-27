// `npm test`: the consent screen says exactly what is sent (B6, legal accuracy) and the
// Privacy section's trade note points where the switch really is (B10), in all 7 languages.
import { test } from "node:test";
import assert from "node:assert/strict";
import { en } from "./locales/en.ts";
import { ptBR } from "./locales/pt-BR.ts";
import { es } from "./locales/es.ts";
import { ru } from "./locales/ru.ts";
import { zhCN } from "./locales/zh-CN.ts";
import { ja } from "./locales/ja.ts";
import { ko } from "./locales/ko.ts";

const ALL = { en, "pt-BR": ptBR, es, ru, "zh-CN": zhCN, ja, ko };

test("the English consent is pseudonymous and names the per-character ID", () => {
  assert.match(en["consent.lead"], /pseudonymous/);
  assert.match(en["consent.lead"], /random ID per character/);
  assert.doesNotMatch(en["consent.lead"] + en["consent.notice"], /linked only|Only counts and categories|anonymous/i);
  assert.match(en["consent.kind.craft"], /mod/);
  assert.match(en["consent.kind.gameplay"], /random ID per character/);
});

for (const [code, c] of Object.entries(ALL)) {
  test(`${code}: the consent notice points to the Choose list`, () => {
    assert.ok(c["consent.notice"].includes(c["consent.choose"]), c["consent.notice"]);
  });
  test(`${code}: the trade note names the Hotkeys section, not "below"`, () => {
    assert.ok(c["settings.trade.note"].includes(c["settings.hotkeys"]), c["settings.trade.note"]);
  });
}
