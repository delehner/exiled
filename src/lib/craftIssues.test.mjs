// `npm test`: the pure helpers behind the Craft view's "why there is no plan".
import { test } from "node:test";
import assert from "node:assert/strict";
import { dropStats, issueMessage, issueStats, rowsOf } from "./craftIssues.ts";

test("the lines of one hybrid are one row, the rest one row each", () => {
  const stats = [{ hybrid: 0 }, { hybrid: 0 }, { hybrid: 1 }, { hybrid: null }, {}, { hybrid: 5 }, { hybrid: 5 }];
  assert.deepEqual(rowsOf(stats), [[0, 1], [2], [3], [4], [5, 6]]);
});

test("issues point at their rows and say what to leave out", () => {
  const issues = [
    { code: "not_in_pool", template: "T", base: "B", stats: [3], drop: [3] },
    { code: "too_many_affixes", side: "suffix", have: 4, max: 3, stats: [4, 5, 6, 7], drop: [7, 3] },
  ];
  assert.deepEqual(issueStats(issues), [3, 4, 5, 6, 7]);
  assert.deepEqual(dropStats(issues), [3, 7]);
});

test("every issue has a message with its values", () => {
  assert.deepEqual(issueMessage({ code: "too_many_affixes", side: "total", have: 8, max: 6, stats: [], drop: [] }), {
    key: "craft.issue.affixes",
    values: { have: 8, max: 6 },
  });
  assert.equal(issueMessage({ code: "no_desecration", template: "X", stats: [0], drop: [0] }).key, "craft.issue.noDesecration");
  assert.equal(issueMessage({ code: "same_group", a: "A", b: "B", stats: [0, 1], drop: [1] }).values.b, "B");
});
