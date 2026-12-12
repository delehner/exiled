import { test } from "node:test";
import assert from "node:assert/strict";
import { clamp, commit, decimalSeparator, format, parse, pasteInto, sanitize } from "./numberInput.ts";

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

test("paste in a decimal field: a lone separator is always the decimal point", () => {
  const three = { min: 0, max: 10_000_000, decimals: 3 };
  for (const sep of [".", ","]) {
    const read = (t, r = three) => parse(sanitize(t, r, sep, "paste"));
    assert.equal(read("1.375"), 1.375, `"1.375" with ${sep}`);
    assert.equal(read("1,375"), 1.375, `"1,375" with ${sep}`);
    assert.equal(read("12.5"), 12.5);
    assert.equal(read("12,5"), 12.5);
    assert.equal(read("1.000.000"), 1000000);
    assert.equal(read("1,000,000"), 1000000);
    assert.equal(read("1,500.25"), 1500.25);
    assert.equal(read("1.500,25"), 1500.25);
    assert.equal(read(".25"), 0.25);
    assert.equal(read("0,125"), 0.125);
    // Worst case: visible and small, never 1000×.
    assert.equal(read("1.500"), 1.5);
    assert.equal(read("0.125", money), 0.12);
  }
});

test("paste into a whole-number field: grouping or a cut, with a notice", () => {
  assert.deepEqual(pasteInto("", 0, 0, "1.500", whole, ","), { text: "1500", caret: 4, notice: true });
  assert.deepEqual(pasteInto("", 0, 0, "2,5", whole, "."), { text: "2", caret: 1, notice: true });
  assert.deepEqual(pasteInto("", 0, 0, "42", whole, "."), { text: "42", caret: 2, notice: false });
  for (const sep of [".", ","]) {
    assert.equal(pasteInto("", 0, 0, "1.500", whole, sep).text, "1500");
    assert.equal(pasteInto("", 0, 0, "1,500", whole, sep).text, "1500");
    assert.equal(pasteInto("", 0, 0, "2,5", whole, sep).text, "2");
    assert.equal(pasteInto("", 0, 0, "2.5", whole, sep).text, "2");
  }
});

test("a minus that cannot stay drops the paste, with a notice", () => {
  assert.deepEqual(pasteInto("12", 2, 2, "-5", whole, "."), { text: "12", caret: 2, notice: true });
  assert.deepEqual(pasteInto("12", 2, 2, "-5", signed, ","), { text: "12", caret: 2, notice: true });
  assert.equal(pasteInto("", 0, 0, "-5", whole, ".").text, "");
  // At the start of a field that takes negatives, it stays.
  assert.deepEqual(pasteInto("", 0, 0, "-5", signed, "."), { text: "-5", caret: 2, notice: false });
  assert.equal(pasteInto("12", 0, 2, "-3,5", signed, ",").text, "-3,5");
});

test("paste in the middle never joins digits across the pasted separator", () => {
  // ".25" after "1500": 1500.25, not 150025.
  assert.equal(pasteInto("1500", 4, 4, ".25", money, ".").text, "1500.25");
  assert.equal(parse(pasteInto("1500", 4, 4, ".25", money, ",").text), 1500.25);
  // Digits pasted after an existing decimal stay decimals (cut to the precision).
  assert.equal(pasteInto("1,5", 3, 3, "00", money, ",").text, "1,50");
  // Replacing a selection.
  assert.equal(pasteInto("999", 0, 3, "12.5", money, ",").text, "12,5");
  // A second decimal point pasted into a decimal number is ignored.
  assert.equal(pasteInto("1.5", 3, 3, "0.25", money, ".").text, "1.50");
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
