import { test } from "node:test";
import assert from "node:assert/strict";
import { clamp, commit, decimalSeparator, format, parse, sanitize } from "./numberInput.ts";

const whole = { min: 0, max: 1_000_000_000 };
const money = { min: 0, max: 10_000_000, decimals: 2 };
const signed = { min: -1e9, max: 1e9, decimals: 2 };

test("only digits stay in a whole-number field", () => {
  assert.equal(sanitize("0dsadasd", whole), "0");
  assert.equal(sanitize("12abc34", whole), "1234");
  assert.equal(sanitize("1e309", whole), "1309");
  assert.equal(sanitize("NaN", whole), "");
  assert.equal(sanitize("-5", whole), "5");
  assert.equal(sanitize("🙂 ٣ 💥", whole), "3");
  assert.equal(sanitize("１２３", whole), "123");
  assert.equal(sanitize("9".repeat(500), whole).length, 16);
});

test("typing: the first separator is decimal in any locale, never grouping", () => {
  assert.equal(sanitize("12.5", money, ","), "12,5"); // pt-BR typed "12.5" → 12.5
  assert.equal(sanitize("12,5", money, ","), "12,5"); // pt-BR typed "12,5" → 12.5
  assert.equal(sanitize("12,5", money, "."), "12.5"); // en typed "12,5" → 12.5
  assert.equal(parse(sanitize("12.5", money, ",")), 12.5);
  assert.equal(parse(sanitize("12,5", money, ".")), 12.5);
  assert.equal(sanitize("1.500", money, "."), "1.50"); // "1.500" typed → 1.5
  assert.equal(sanitize("1.500", money, ","), "1,50");
  assert.equal(parse(sanitize("1.500", money, ",")), 1.5);
  assert.equal(sanitize("0.125", money, "."), "0.12");
  assert.equal(sanitize("12.345", money, "."), "12.34");
  assert.equal(sanitize("1.2.3", money, "."), "1.23");
  assert.equal(sanitize("1,2.3", money, "."), "1.23");
  // A whole-number field ignores separators.
  assert.equal(sanitize("1.500", whole, ","), "1500");
  assert.equal(sanitize("1,500", whole, "."), "1500");
  assert.equal(sanitize("-3.5", money), "3.5");
  assert.equal(sanitize("-3.5", signed), "-3.5");
  assert.equal(sanitize("3-5", signed), "35");
});

test('typing "1" "." "5" "0" "0" stays 1.5, never 1500', () => {
  let text = "";
  const values = [];
  for (const key of ["1", ".", "5", "0", "0"]) {
    text = sanitize(text + key, money, ".");
    values.push(parse(text));
  }
  assert.equal(text, "1.50");
  assert.deepEqual(values, [1, 1, 1.5, 1.5, 1.5]);
});

test("paste: guess only when it is unambiguous, else the locale decides", () => {
  assert.equal(sanitize("1,500.25", money, ".", "paste"), "1500.25");
  assert.equal(sanitize("1,500.25", money, ",", "paste"), "1500,25");
  assert.equal(sanitize("1.500,25", money, ",", "paste"), "1500,25");
  assert.equal(sanitize("1.500,25", money, ".", "paste"), "1500.25");
  assert.equal(sanitize("1.000.000", money, ".", "paste"), "1000000");
  // An empty or zero integer part: always decimal.
  assert.equal(sanitize("0.125", money, ",", "paste"), "0,12");
  assert.equal(sanitize(".5", money, ",", "paste"), ",5");
  assert.equal(sanitize("0,125", money, ".", "paste"), "0.12");
  // Ambiguous: the locale's separator is decimal, the other is grouping.
  assert.equal(sanitize("1.500", money, ",", "paste"), "1500");
  assert.equal(sanitize("1.500", money, ".", "paste"), "1.50");
  assert.equal(sanitize("12.345", money, ".", "paste"), "12.34");
  assert.equal(sanitize("1.500", whole, ",", "paste"), "1500");
  assert.equal(sanitize("1.500", whole, ".", "paste"), "1");
});

test("parse never gives NaN", () => {
  assert.equal(parse(""), null);
  assert.equal(parse("-"), null);
  assert.equal(parse("1,5"), 1.5);
  assert.equal(parse("abc"), null);
  assert.equal(parse("1e309"), null);
});

test("values are clamped and rounded", () => {
  assert.equal(clamp(NaN, whole), null);
  assert.equal(clamp(Infinity, whole), null);
  assert.equal(clamp(-4, whole), 0);
  assert.equal(clamp(2e9, whole), 1e9);
  assert.equal(clamp(1.239, money), 1.24);
  assert.equal(clamp(-0.001, signed), 0);
});

test("an empty field commits to null, 0 or the previous value", () => {
  assert.equal(commit("", whole, "null", 5), null);
  assert.equal(commit("", whole, "zero", 5), 0);
  assert.equal(commit("", { min: 1, max: 100 }, "previous", 42), 42);
  assert.equal(commit("", { min: 1, max: 100 }, "previous", null), 1);
  assert.equal(commit("250", { min: 1, max: 100 }, "previous", 42), 100);
  assert.equal(commit("0", { min: 1, max: 100 }, "previous", 42), 1);
});

test("the locale's decimal separator is shown", () => {
  assert.equal(decimalSeparator("pt-BR"), ",");
  assert.equal(decimalSeparator("en"), ".");
  assert.equal(format(1.5, money, ","), "1,5");
  assert.equal(format(null, money), "");
  assert.equal(format(NaN, money), "");
});
