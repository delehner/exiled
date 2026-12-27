// The meta-test of the rule registry (RULES.md, rule R-REL-002): every rule has tests that
// exist, and the change guard asks for Denilson's authorization on a changed or removed rule.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { REGISTRY, ROOT, TRAILER, changeProblems, findTest, parseProtected, parseRules, registryProblems } from "./check-rules.mjs";

const readRepo = (f) => {
  const p = join(ROOT, f);
  return existsSync(p) ? readFileSync(p, "utf8") : null;
};

test("every rule has a test and every listed test exists", () => {
  const { rules, problems } = registryProblems(readFileSync(join(ROOT, REGISTRY), "utf8"), readRepo);
  assert.ok(rules.length >= 50, `only ${rules.length} rules`);
  assert.deepEqual(problems, []);
});

test("the registry check refuses a rule without tests, a missing test and a bad id", () => {
  const files = { "a.test.mjs": 'test("real one", () => {});\ntest.todo("later");\n', "b.rs": "#[test]\n#[ignore = \"x\"]\nfn waits() {}\n#[test]\nfn runs() { assert!(true); }\n" };
  const read = (f) => files[f] ?? null;
  const text = [
    "### R-ABC-001",
    "ok",
    "Tests: `node:a.test.mjs::real one`, `rust:b.rs::runs`",
    "### R-ABC-002",
    "Tests:",
    "### R-ABC-003",
    "Tests: `node:a.test.mjs::gone`, `rust:nofile.rs::x`, `bad id`",
    "### bad",
    "Tests: `node:a.test.mjs::later`, `rust:b.rs::waits`",
    "### R-ABC-004",
    "Tests: `rust:src-tauri/x.rs::y`",
  ].join("\n");
  const { problems, pending } = registryProblems(text, (f) => (f === "src-tauri/x.rs" ? "#[test]\nfn y() {}" : read(f)));
  const joined = problems.join("\n");
  assert.doesNotMatch(joined, /R-ABC-001/);
  assert.match(joined, /R-ABC-002.*no test enforces it/);
  assert.match(joined, /R-ABC-003.*no such test in a\.test\.mjs/);
  assert.match(joined, /R-ABC-003.*no file nofile\.rs/);
  assert.match(joined, /R-ABC-003.*malformed test id/);
  assert.match(joined, /bad .*the id must look like R-AREA-NNN/);
  assert.match(joined, /R-ABC-004.*runs on Linux CI/);
  assert.deepEqual(pending, ["bad: node:a.test.mjs::later", "bad: rust:b.rs::waits"]);
});

test("tests are found with their attributes, async Rust tests included", () => {
  const rs = "#[tokio::test]\nasync fn a() { x(); }\n\n#[test]\nfn b() {\n    if y { z(); }\n}\nfn helper() {}\n";
  assert.equal(findTest(rs, "rust", "a")?.text, "#[tokio::test]\nasync fn a() { x(); }");
  assert.match(findTest(rs, "rust", "b").text, /if y \{ z\(\); \}\n\}$/);
  assert.equal(findTest(rs, "rust", "helper"), null, "a fn without #[test] is not a test");
  assert.equal(findTest('it("x (y)", () => { f("(") });', "node", "x (y)")?.pending, false);
});

test("the rules parse as one ### heading and one Tests line each", () => {
  const rules = parseRules(readFileSync(join(ROOT, REGISTRY), "utf8"));
  const ids = rules.map((r) => r.id);
  assert.equal(new Set(ids).size, ids.length);
  for (const id of ["R-INV-010", "R-INV-011", "R-POL-001", "R-TEL-001", "R-SITE-001", "R-DESIGN-001", "R-DESIGN-002"]) assert.ok(ids.includes(id), id);
});

// A throwaway repository, under ~/.cache (or the CI runner's temp), never /tmp.
function sandbox() {
  const base = process.env.RUNNER_TEMP ?? join(homedir(), ".cache");
  mkdirSync(base, { recursive: true });
  const dir = mkdtempSync(join(base, "rules-test-"));
  const git = (...args) => execFileSync("git", args, { cwd: dir, encoding: "utf8" }).trim();
  git("init", "-q");
  git("config", "user.email", "rules@test.invalid");
  git("config", "user.name", "rules test");
  git("config", "commit.gpgsign", "false");
  const commit = (files, message) => {
    for (const [f, text] of Object.entries(files)) {
      if (text === null) rmSync(join(dir, f));
      else writeFileSync(join(dir, f), text);
    }
    git("add", "-A");
    git("commit", "-q", "--allow-empty", "-m", message);
    return git("rev-parse", "HEAD");
  };
  return { dir, commit, done: () => rmSync(dir, { recursive: true, force: true }) };
}

const RULES = "# rules\n\n### R-ABC-001\nOne.\nTests: `rust:t.rs::kept`\n";
const SRC = "#[test]\nfn kept() {\n    assert_eq!(1, 1);\n}\n";
const OK = "\n\nRule-change-authorized-by: Denilson (2026-12-14: \"pode mudar\")";

test("a changed or removed rule or listed test needs the authorization trailer", () => {
  const s = sandbox();
  try {
    const base = s.commit({ "RULES.md": RULES, "t.rs": SRC }, "init");
    const edit = s.commit({ "RULES.md": RULES.replace("One.", "Weaker.") }, "docs: weaken a rule");
    assert.equal(changeProblems(base, edit, s.dir).length, 1);
    const body = s.commit({ "t.rs": SRC.replace("1, 1", "1, 2") }, "test: change it");
    const ignored = s.commit({ "t.rs": SRC.replace("#[test]\n", "#[test]\n#[ignore]\n") }, "test: turn it off");
    const bad = changeProblems(edit, ignored, s.dir);
    assert.deepEqual(bad.map((b) => b.what[0].split(":")[1].trim()), ["test changed", "test turned off"]);
    const back = s.commit({ "t.rs": SRC }, `test: back on${OK}`);
    const gone = s.commit({ "t.rs": "fn other() {}\n" }, "test: remove it");
    assert.deepEqual(changeProblems(back, gone, s.dir).map((b) => b.what[0].split(":")[1].trim()), ["test removed or renamed"]);
    assert.ok(body);
    // With the trailer, the same kind of change passes.
    const s2 = s.commit({ "RULES.md": RULES.replace("One.", "Other.") }, `docs: reword${OK}`);
    assert.deepEqual(changeProblems(gone, s2, s.dir), []);
    assert.ok(TRAILER.test(`x${OK}`));
    assert.ok(!TRAILER.test("x\n\nRule-change-authorized-by: someone"));
  } finally {
    s.done();
  }
});

test("adding a rule or a test needs no trailer", () => {
  const s = sandbox();
  try {
    const base = s.commit({ "RULES.md": RULES, "t.rs": SRC }, "init");
    const head = s.commit(
      {
        "RULES.md": `${RULES}\n### R-ABC-002\nTwo.\nTests: \`rust:t.rs::added\`\n`,
        "t.rs": `${SRC}\n#[test]\nfn added() {}\n`,
        "other.rs": "fn code_change() {}\n",
      },
      "feat: a new rule with its test",
    );
    // A pending test turned on is no weakening either.
    const pendingBase = s.commit({ "t.rs": `${SRC}\n#[test]\n#[ignore = "pending"]\nfn added() {}\n` }, `test: park it${OK}`);
    const on = s.commit({ "t.rs": `${SRC}\n#[test]\nfn added() { assert!(true); }\n` }, "test: turn the pending test on");
    assert.deepEqual(changeProblems(base, head, s.dir), []);
    assert.deepEqual(changeProblems(pendingBase, on, s.dir), []);
  } finally {
    s.done();
  }
});

test("a test id added to a rule, or a pending id replaced by the real test, needs no trailer", () => {
  const s = sandbox();
  try {
    const pend = 'import { test } from "node:test";\ntest.todo("later");\n';
    const rules = `${RULES}\n### R-ABC-002\nTwo.\nTests: \`node:p.test.mjs::later\`\n`;
    const base = s.commit({ "RULES.md": rules, "t.rs": SRC, "p.test.mjs": pend }, "init");
    const head = s.commit(
      {
        "RULES.md": rules
          .replace("Tests: `rust:t.rs::kept`", "Tests: `rust:t.rs::kept`, `rust:t.rs::more`")
          .replace("Tests: `node:p.test.mjs::later`", "Tests: `rust:t.rs::real`"),
        "t.rs": `${SRC}\n#[test]\nfn more() {}\n#[test]\nfn real() {}\n`,
        "p.test.mjs": 'import { test } from "node:test";\n',
      },
      "test: more tests and the real one for R-ABC-002",
    );
    assert.deepEqual(changeProblems(base, head, s.dir), []);
    // Dropping an enforced id is a weakening.
    const drop = s.commit({ "RULES.md": rules.replace("Tests: `rust:t.rs::kept`", "Tests: `rust:t.rs::more`") }, "docs: drop a test");
    assert.match(changeProblems(head, drop, s.dir)[0].what.join("\n"), /test dropped from the rule: rust:t\.rs::kept/);
  } finally {
    s.done();
  }
});

test("the harness files are protected: a changed or removed line needs the trailer", () => {
  const s = sandbox();
  try {
    const rules = `${RULES}\nProtected: \`guard.mjs\`\n`;
    assert.deepEqual(parseProtected(rules), ["guard.mjs"]);
    const base = s.commit({ "RULES.md": rules, "t.rs": SRC, "guard.mjs": "const strict = true;\n" }, "init");
    const added = s.commit({ "guard.mjs": "const strict = true;\nconst more = 1;\n" }, "test: a new guard");
    assert.deepEqual(changeProblems(base, added, s.dir), []);
    const loose = s.commit({ "guard.mjs": "const strict = false;\nconst more = 1;\n" }, "chore: relax");
    assert.match(changeProblems(added, loose, s.dir)[0].what[0], /guard\.mjs: protected harness line changed/);
  } finally {
    s.done();
  }
});

test("a merge commit is checked for what it rewrote, not for what it merged", () => {
  const s = sandbox();
  try {
    const git = (...a) => execFileSync("git", a, { cwd: s.dir, encoding: "utf8" }).trim();
    const base = s.commit({ "RULES.md": RULES, "t.rs": SRC }, "init");
    const main = git("rev-parse", "--abbrev-ref", "HEAD");
    git("switch", "-q", "-c", "side");
    s.commit({ "RULES.md": RULES.replace("One.", "Side.") }, `docs: authorized${OK}`);
    git("switch", "-q", main);
    s.commit({ "other.rs": "fn x() {}\n" }, "feat: unrelated");
    git("merge", "-q", "--no-ff", "--no-edit", "side");
    assert.deepEqual(changeProblems(base, "HEAD", s.dir), [], "a clean merge of an authorized change passes");
    // A merge that rewrites the rule while merging (an evil merge) is caught.
    git("switch", "-q", "-c", "side2", base);
    s.commit({ "other2.rs": "fn y() {}\n" }, "feat: side work");
    git("switch", "-q", main);
    const before = git("rev-parse", "HEAD");
    git("merge", "-q", "--no-ff", "--no-commit", "side2");
    writeFileSync(join(s.dir, "RULES.md"), RULES.replace("One.", "Gutted."));
    git("add", "-A");
    git("commit", "-q", "--no-edit");
    const bad = changeProblems(before, "HEAD", s.dir);
    assert.equal(bad.length, 1);
    assert.match(bad[0].what[0], /line changed or removed: Side\./);
  } finally {
    s.done();
  }
});

test("commits that exactly cancel each other on a listed test's file need no trailer", () => {
  const s = sandbox();
  try {
    const base = s.commit({ "RULES.md": RULES, "t.rs": SRC }, "init");
    // A pair: a listed test changed, then put back byte for byte.
    s.commit({ "t.rs": SRC.replace("1, 1", "1, 2") }, "test: change it");
    const pair = s.commit({ "t.rs": SRC }, "test: put it back");
    assert.deepEqual(changeProblems(base, pair, s.dir), []);
    // A span: changed, partly restored, then byte for byte; the file is back, nothing is flagged.
    s.commit({ "t.rs": `${SRC.replace("1, 1", "1, 2")}// note\n` }, "test: change it again");
    s.commit({ "t.rs": `${SRC}// note\n` }, "test: restore the test");
    const span = s.commit({ "t.rs": SRC }, "chore: drop the note");
    assert.deepEqual(changeProblems(pair, span, s.dir), []);
    // Not put back byte for byte within the range: still flagged, and only the change.
    const change = s.commit({ "t.rs": SRC.replace("1, 1", "1, 3") }, "test: change it for good");
    const other = s.commit({ "t.rs": `${SRC.replace("1, 1", "1, 3")}// more\n` }, "chore: unrelated");
    const bad = changeProblems(span, other, s.dir);
    assert.deepEqual(bad.map((b) => b.subject), ["test: change it for good"]);
    assert.ok(change);
    // A rule weakened and put back by the same pair passes too.
    const weak = s.commit({ "RULES.md": RULES.replace("One.", "Weaker.") }, "docs: weaken");
    const back = s.commit({ "RULES.md": RULES }, "docs: back");
    assert.deepEqual(changeProblems(other, back, s.dir), []);
    assert.ok(weak);
  } finally {
    s.done();
  }
});
