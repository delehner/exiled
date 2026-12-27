// `npm test`: Ajustes' section tabs fit in every language (B14): a label wraps onto a second
// line instead of being cut, and no single word is longer than a tab (about 12 characters at
// the default 520 px overlay; ru "Конфиденциальность" was 18 and overflowed).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { SECTIONS } from "./sections.ts";
import { en } from "../i18n/locales/en.ts";
import { ptBR } from "../i18n/locales/pt-BR.ts";
import { es } from "../i18n/locales/es.ts";
import { ru } from "../i18n/locales/ru.ts";
import { zhCN } from "../i18n/locales/zh-CN.ts";
import { ja } from "../i18n/locales/ja.ts";
import { ko } from "../i18n/locales/ko.ts";

const MAX_WORD = 12;

test("no section label has a word longer than a tab, in any language", () => {
  for (const [code, c] of Object.entries({ en, "pt-BR": ptBR, es, ru, "zh-CN": zhCN, ja, ko })) {
    for (const s of SECTIONS) {
      for (const word of c[s.label].split(/\s+/)) assert.ok([...word].length <= MAX_WORD, `${code} ${s.label}: "${word}"`);
    }
  }
});

test("a section label wraps instead of being cut", () => {
  const panel = readFileSync(new URL("../SettingsPanel.svelte", import.meta.url), "utf8");
  const rule = panel.slice(panel.indexOf(".tile span {"), panel.indexOf("}", panel.indexOf(".tile span {")));
  assert.doesNotMatch(rule, /nowrap|ellipsis/);
});
