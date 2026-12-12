// `npm test` (node --test; Node runs the TypeScript catalogs directly): every locale has every key of
// the English catalog, the same placeholders, the plural forms its language needs, and no
// empty text.
import { test } from "node:test";
import assert from "node:assert/strict";
import { en } from "./locales/en.ts";
import { ptBR } from "./locales/pt-BR.ts";
import { es } from "./locales/es.ts";
import { ru } from "./locales/ru.ts";
import { zhCN } from "./locales/zh-CN.ts";
import { ja } from "./locales/ja.ts";
import { ko } from "./locales/ko.ts";

const LOCALES = { "pt-BR": ptBR, es, ru, "zh-CN": zhCN, ja, ko };
const english = en;

const texts = (m) => (typeof m === "string" ? [m] : Object.values(m));
const placeholders = (m) =>
  [...new Set(texts(m).flatMap((t) => [...t.matchAll(/\{(\w+)\}/g)].map((x) => x[1])))].filter((p) => p !== "count").sort();

for (const [code, catalog] of Object.entries(LOCALES)) {
  test(`${code} has exactly the English keys`, () => {
    assert.deepEqual(Object.keys(catalog).sort(), Object.keys(english).sort());
  });

  test(`${code} keeps every placeholder`, () => {
    for (const [key, message] of Object.entries(english)) {
      assert.deepEqual(placeholders(catalog[key]), placeholders(message), `${code} ${key}`);
    }
  });

  test(`${code} has the plural forms its language needs`, () => {
    const needed = new Intl.PluralRules(code).resolvedOptions().pluralCategories;
    for (const [key, message] of Object.entries(english)) {
      if (typeof message === "string") continue;
      const m = catalog[key];
      assert.equal(typeof m, "object", `${code} ${key} is not plural`);
      for (const form of needed) assert.ok(m[form] ?? (form === "other"), `${code} ${key} lacks "${form}"`);
    }
  });

  test(`${code} has no empty text`, () => {
    for (const [key, message] of Object.entries(catalog)) {
      for (const text of texts(message)) assert.ok(text.trim().length > 0, `${code} ${key}`);
    }
  });
}

test("no Interlude label: PoE 2 1.0 replaced the interludes with Acts 5 and 6", () => {
  for (const catalog of [english, ...Object.values(LOCALES)]) {
    assert.ok(!("activeGuide.interlude" in catalog));
  }
  assert.ok(english["activeGuide.act"].includes("{act}"));
  assert.ok(english["guide.campaign.notInGuide"].includes("{area}"));
});

test("English plurals have one and other", () => {
  for (const [key, message] of Object.entries(english)) {
    if (typeof message !== "string") assert.ok(message.one && message.other, key);
  }
});
