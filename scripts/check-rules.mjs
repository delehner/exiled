#!/usr/bin/env node
// The rule registry's harness (RULES.md). Self-contained: Node 18+ and git, no packages.
//
//   node scripts/check-rules.mjs registry            every rule has tests and every test exists
//   node scripts/check-rules.mjs changes BASE HEAD   a rule or a listed test changed or removed
//                                                    between BASE and HEAD needs the trailer
//
// RULES.md format: one `### <ID>` heading per rule (ID like `R-INV-003`), and under it a line
//   Tests: `<test id>`, `<test id>`
// Test ids:
//   rust:<file>::<fn>       a #[test] fn in that file (crates/ and xtask/ run on Linux CI)
//   node:<file>::<name>     a node:test `test("<name>"` / `it("<name>"` in that file
//   monkey:<file>::<text>   a check in the monkey test, found by its literal text
// A Rust test with #[ignore] or a node test.todo is pending: it is listed, but not enforced.
//
// A `Protected: `<file>`, ...` line in RULES.md names the harness's own files (this script,
// the guards): a line changed or removed there counts like a rule change.
//
// Changing, weakening or removing a rule needs Denilson's explicit authorization, recorded in
// every commit that touches it as a trailer:
//   Rule-change-authorized-by: Denilson (YYYY-MM-DD: <short quote of his order>)
// Adding rules, tests or test ids needs no trailer. A pending test turned on, or replaced by
// the real one, needs none either. The trailer is a declaration: CI checks it is there, the
// review checks it is true.

import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

export const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
export const REGISTRY = "RULES.md";
export const TRAILER = /^Rule-change-authorized-by: Denilson \(\d{4}-\d{2}-\d{2}: .+\)\s*$/m;
const ID = /^R-[A-Z][A-Z0-9]*-\d{3}$/;

/** The rules of a RULES.md text: [{ id, line, tests: [testId] }]. */
export function parseRules(text) {
  const rules = [];
  let current = null;
  text.split(/\r?\n/).forEach((line, i) => {
    const h = line.match(/^###\s+(\S+)\s*$/);
    if (h) {
      current = { id: h[1], line: i + 1, tests: [], testsLines: 0 };
      rules.push(current);
      return;
    }
    if (/^#{1,3}\s/.test(line)) {
      current = null;
      return;
    }
    const t = line.match(/^Tests:\s*(.*)$/);
    if (t && current) {
      current.testsLines++;
      for (const m of t[1].matchAll(/`([^`]+)`/g)) current.tests.push(m[1]);
    }
  });
  return rules;
}

/** `{ kind, file, name }` of a test id, or null when malformed. */
export function parseTestId(id) {
  const m = id.match(/^(rust|node|monkey):([^:]+)::(.+)$/);
  return m ? { kind: m[1], file: m[2], name: m[3] } : null;
}

const escape = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/** From `open` (an index of `(` or `{`), the index just past its matching close. */
function balanced(src, open) {
  const pairs = { "(": ")", "{": "}" };
  const o = src[open];
  const c = pairs[o];
  let depth = 0;
  for (let i = open; i < src.length; i++) {
    if (src[i] === o) depth++;
    else if (src[i] === c && --depth === 0) return i + 1;
  }
  return src.length;
}

/**
 * The test's text in `src` (attributes included, so an added #[ignore] is a change), and
 * whether it is pending (#[ignore] / test.todo); null when the file has no such test.
 */
export function findTest(src, kind, name) {
  if (kind === "rust") {
    const re = new RegExp(`((?:#\\[[^\\]]*\\]\\s*)*)(?:pub(?:\\([^)]*\\))?\\s+)?(?:async\\s+)?fn\\s+${escape(name)}\\s*\\(`, "g");
    for (const m of src.matchAll(re)) {
      const attrs = m[1];
      if (!/#\[(?:\w+::)*test\b/.test(attrs)) continue;
      const brace = src.indexOf("{", m.index + m[0].length);
      const end = balanced(src, brace);
      return { text: src.slice(m.index, end), pending: /#\[ignore/.test(attrs) };
    }
    return null;
  }
  if (kind === "node") {
    const re = new RegExp(`\\b(test|it)(\\.todo|\\.skip)?\\(\\s*(["'\`])${escape(name)}\\3`, "g");
    const m = re.exec(src);
    if (!m) return null;
    const open = m.index + m[1].length + (m[2] ?? "").length;
    return { text: src.slice(m.index, balanced(src, open)), pending: Boolean(m[2]) };
  }
  if (kind === "monkey") {
    return src.includes(name) ? { text: name, pending: false } : null;
  }
  return null;
}

/** Problems of the registry against the files read by `read(path)` (null = missing). */
export function registryProblems(text, read) {
  const problems = [];
  const pending = [];
  const rules = parseRules(text);
  if (rules.length === 0) problems.push(`${REGISTRY} has no rule`);
  const seen = new Set();
  for (const r of rules) {
    const at = `${r.id} (${REGISTRY}:${r.line})`;
    if (!ID.test(r.id)) problems.push(`${at}: the id must look like R-AREA-NNN`);
    if (seen.has(r.id)) problems.push(`${at}: duplicate id`);
    seen.add(r.id);
    if (r.testsLines !== 1) problems.push(`${at}: needs exactly one "Tests:" line`);
    if (r.tests.length === 0) problems.push(`${at}: no test enforces it`);
    let linux = 0;
    for (const id of r.tests) {
      const t = parseTestId(id);
      if (!t) {
        problems.push(`${at}: malformed test id \`${id}\``);
        continue;
      }
      const src = read(t.file);
      if (src === null) {
        problems.push(`${at}: \`${id}\`: no file ${t.file}`);
        continue;
      }
      const found = findTest(src, t.kind, t.name);
      if (!found) {
        problems.push(`${at}: \`${id}\`: no such test in ${t.file}`);
        continue;
      }
      if (found.pending) pending.push(`${r.id}: ${id}`);
      if (!t.file.startsWith("src-tauri/")) linux++;
    }
    if (r.tests.length && linux === 0) problems.push(`${at}: needs a test that runs on Linux CI (not only src-tauri/)`);
  }
  return { rules, problems, pending };
}

function git(args, cwd = ROOT) {
  return execFileSync("git", args, { cwd, encoding: "utf8", maxBuffer: 64 << 20 });
}

function showAt(rev, path, cwd = ROOT) {
  try {
    return execFileSync("git", ["show", `${rev}:${path}`], { cwd, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"], maxBuffer: 64 << 20 });
  } catch {
    return null;
  }
}

/** The files a `Protected:` line of RULES.md names (the harness itself). */
export function parseProtected(text) {
  const m = (text ?? "").match(/^Protected:\s*(.*)$/m);
  return m ? [...m[1].matchAll(/`([^`]+)`/g)].map((x) => x[1]) : [];
}

/** Non-empty lines of `text` other than `Tests:` lines, with their counts. */
function protectedLines(text) {
  const counts = new Map();
  for (const l of (text ?? "").split(/\r?\n/)) {
    const t = l.trim();
    if (!t || /^Tests:/.test(t)) continue;
    counts.set(t, (counts.get(t) ?? 0) + 1);
  }
  return counts;
}

/**
 * What `c` weakens against `parent`: RULES.md lines changed or removed (a rule's `Tests:` line
 * compared by id: an id added is free, an enforced id dropped is not), a rule removed, a
 * listed test changed, turned off or removed (a pending one may change freely), and any line
 * changed or removed in a protected file of the harness. Additions are always free.
 */
function weakenings(parent, c, cwd, at) {
  const what = [];
  // Each weakening is a message tagged with the file it is about (see `cancelled`).
  const push = (msg, file) => what.push(Object.assign(new String(msg), { file }));
  const before = at(parent, REGISTRY);
  if (before === null) return what;
  const after = at(c, REGISTRY) ?? "";
  const now = protectedLines(after);
  for (const [line, n] of protectedLines(before)) {
    if ((now.get(line) ?? 0) < n) push(`${REGISTRY}: line changed or removed: ${line.slice(0, 100)}`, REGISTRY);
  }
  const afterRules = new Map(parseRules(after).map((r) => [r.id, r]));
  const enforced = (rev, id) => {
    const t = parseTestId(id);
    const src = t && at(rev, t.file);
    const found = src ? findTest(src, t.kind, t.name) : null;
    return found && !found.pending ? found : null;
  };
  for (const r of parseRules(before)) {
    const later = afterRules.get(r.id);
    if (!later) {
      push(`${r.id}: rule removed`, REGISTRY);
      continue;
    }
    for (const id of r.tests) {
      const was = enforced(parent, id);
      if (!was) continue;
      if (!later.tests.includes(id)) {
        push(`${r.id}: test dropped from the rule: ${id}`, REGISTRY);
        continue;
      }
      const t = parseTestId(id);
      const src = at(c, t.file);
      const is = src === null ? null : findTest(src, t.kind, t.name);
      if (!is) push(`${r.id}: test removed or renamed: ${id}`, t.file);
      else if (is.pending) push(`${r.id}: test turned off: ${id}`, t.file);
      else if (is.text !== was.text) push(`${r.id}: test changed: ${id}`, t.file);
    }
  }
  for (const f of parseProtected(before)) {
    const old = at(parent, f);
    if (old === null) continue;
    const kept = protectedLines(at(c, f) ?? "");
    for (const [line, n] of protectedLines(old)) {
      if ((kept.get(line) ?? 0) < n) {
        push(`${f}: protected harness line changed or removed: ${line.slice(0, 100)}`, f);
        break;
      }
    }
  }
  return what;
}

/**
 * Commits between `base` and `head` that change or remove a rule, a listed test or the
 * harness without the trailer: [{ commit, subject, what: [..] }]. A merge commit counts only
 * for what the merged side did not do itself (a conflict resolution that rewrote something).
 */
export function changeProblems(base, head, cwd = ROOT) {
  const commits = git(["rev-list", "--reverse", `${base}..${head}`], cwd).split("\n").filter(Boolean);
  const cache = new Map();
  const at = (rev, file) => {
    const k = `${rev}:${file}`;
    if (!cache.has(k)) cache.set(k, showAt(rev, file, cwd));
    return cache.get(k);
  };
  const flagged = [];
  for (const c of commits) {
    const parents = git(["rev-list", "--parents", "-n", "1", c], cwd).trim().split(/\s+/).slice(1);
    let what = parents.length ? weakenings(parents[0], c, cwd, at) : [];
    // A merge: what the merged side already did against the common ancestor (checked in its
    // own commits) is explained; anything else is the merge's own rewrite.
    for (const p of parents.slice(1)) {
      const mb = git(["merge-base", parents[0], p], cwd).trim();
      const merged = new Set(weakenings(mb, p, cwd, at).map(String));
      what = what.filter((w) => !merged.has(String(w)));
    }
    if (what.length) flagged.push({ c, parent: parents[0], what });
  }
  cancelled(flagged, at, commits);
  const out = [];
  for (const { c, what } of flagged) {
    if (what.length === 0) continue;
    const message = git(["log", "-1", "--format=%B", c], cwd);
    if (TRAILER.test(message)) continue;
    out.push({ commit: c.slice(0, 12), subject: message.split("\n")[0], what: what.map(String) });
  }
  return out;
}

/**
 * Drops, in place, the weakenings of commits in the range that exactly cancel each other on a
 * file (Denilson 2026-12-14, "Ajustar a checagem"): commit A changed a protected or listed-test
 * file and a later commit B in the range put it back byte for byte (the file at B equals the
 * file before A). Nothing about that file changed across A..B, so the weakenings on that file
 * of A, B and any commit between them are dropped. Anything else they did stays.
 */
export function cancelled(flagged, at, order) {
  const index = new Map(order.map((c, i) => [c, i]));
  for (const A of flagged) {
    if (!A.parent) continue;
    for (const file of new Set(A.what.map((w) => w.file))) {
      const before = at(A.parent, file);
      if (before === null) continue;
      const from = index.get(A.c);
      const to = order.findIndex((c, i) => i > from && at(c, file) === before);
      if (to < 0) continue;
      for (const F of flagged) {
        const i = index.get(F.c);
        if (i >= from && i <= to) F.what = F.what.filter((w) => w.file !== file);
      }
    }
  }
}

function main(argv) {
  const [mode, base, head] = argv;
  if (mode === "registry") {
    const path = join(ROOT, REGISTRY);
    if (!existsSync(path)) {
      console.error(`${REGISTRY} is missing`);
      return 1;
    }
    const read = (f) => {
      const p = join(ROOT, f);
      return existsSync(p) ? readFileSync(p, "utf8") : null;
    };
    const { rules, problems, pending } = registryProblems(readFileSync(path, "utf8"), read);
    for (const p of pending) console.log(`pending (not enforced yet): ${p}`);
    for (const p of problems) console.error(`::error file=${REGISTRY}::${p}`);
    console.log(`${rules.length} rules, ${rules.reduce((n, r) => n + r.tests.length, 0)} test ids, ${pending.length} pending, ${problems.length} problem(s)`);
    return problems.length ? 1 : 0;
  }
  if (mode === "changes" && base && head) {
    if (/^0+$/.test(base)) {
      console.log("No base commit (new branch): nothing to compare.");
      return 0;
    }
    const bad = changeProblems(base, head);
    for (const b of bad) {
      console.error(`::error::${b.commit} "${b.subject}" changes rules without Denilson's authorization:`);
      for (const w of b.what) console.error(`  - ${w}`);
    }
    if (bad.length) {
      console.error(
        "\nA rule, or a test RULES.md lists, may change or go only with Denilson's explicit authorization." +
          "\nAdd to each of these commits the trailer:" +
          "\n  Rule-change-authorized-by: Denilson (YYYY-MM-DD: <short quote of his order>)",
      );
      return 1;
    }
    console.log("No rule or listed test changed or removed without authorization.");
    return 0;
  }
  console.error("usage: check-rules.mjs registry | changes <base> <head>");
  return 2;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  process.exit(main(process.argv.slice(2)));
}
