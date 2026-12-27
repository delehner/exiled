// Static guards for R-POL-016 ("exiled never freezes the PC"): the code Linux CI cannot run
// (the Windows hooks, the sampler) is read, and what could stall the whole machine is looked
// for. Each test name is the id RULES.md lists. They cannot prove that no freeze exists; they
// keep the known ways of causing one out.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { ROOT } from "./check-rules.mjs";

const read = (f) => readFileSync(join(ROOT, f), "utf8");

/** The body (between the braces) of the Rust fn whose signature contains `signature`. */
export function fnBody(text, signature) {
  const at = text.indexOf(signature);
  assert.ok(at >= 0, `${signature} not found`);
  let i = text.indexOf("{", text.indexOf(")", at));
  const start = i + 1;
  for (let depth = 0; i < text.length; i++) {
    if (text[i] === "{") depth++;
    if (text[i] === "}" && --depth === 0) return text.slice(start, i);
  }
  throw new Error(`${signature}: unbalanced braces`);
}

/** The text of a Rust body without `//` comments. */
const noComments = (text) => text.replace(/\/\/.*$/gm, "");

/** What must never run inside code that the whole desktop waits for. */
const BLOCKING = [
  /\block\s*\(/,
  /\.lock\s*\(/,
  /\.read\s*\(/,
  /\.write\s*\(/,
  /\.recv\w*\s*\(/,
  /\.send\s*\(/,
  /\bsleep\b/,
  /\bjoin\s*\(/,
  /\bblock_on\b/,
  /\.await\b/,
  /\bspawn\w*\s*\(/,
  /\blog::/,
  /\bprintln!/,
  /\bfs::/,
  /\bFile\b/,
  /\bemit\w*\s*\(/,
  /\binvoke\w*\s*\(/,
  /\bSendMessage\w*\s*\(/,
  /\bWaitFor\w+\s*\(/,
];

/** The blocking constructs found in `body`. */
export function blockingCalls(body) {
  const code = noComments(body);
  return BLOCKING.filter((re) => re.test(code)).map(String);
}

test("guard: the input hook callbacks never block and always pass the event on", () => {
  const text = read("src-tauri/src/inventory.rs");
  for (const signature of [
    'unsafe extern "system" fn hook(',
    'unsafe extern "system" fn mouse_hook(',
  ]) {
    const body = fnBody(text, signature);
    assert.deepEqual(blockingCalls(body), [], `${signature} blocks`);
    assert.match(body, /try_send\(/, `${signature} must leave the event with a non-blocking send`);
    assert.match(body, /CallNextHookEx\(/, `${signature} must pass the event on`);
  }
});

test("guard: the blocking-call detector catches what it is meant to catch", () => {
  const clean = "let _ = tx.try_send(x); CallNextHookEx(null, code, w, l)";
  assert.deepEqual(blockingCalls(clean), []);
  for (const bad of [
    "STATE.lock().unwrap();",
    "std::thread::sleep(d);",
    "tx.send(x).unwrap();",
    "log::info!(\"key\");",
    "std::fs::write(p, b);",
    "rx.recv().ok();",
  ]) {
    assert.notDeepEqual(blockingCalls(`${clean} ${bad}`), [], bad);
  }
  // A comment saying "no lock here" is not a lock.
  assert.deepEqual(blockingCalls(`${clean} // no lock( here, no sleep`), []);
});

test("guard: the diagnostics sampler never waits for the main thread", () => {
  const text = noComments(read("src-tauri/src/diagnostics.rs"));
  assert.match(text, /run_on_main_thread\(/, "the main thread is only pinged");
  assert.match(text, /const WAIT: Duration/, "the wait for the answer is bounded");
  assert.match(text, /asked\.elapsed\(\) < WAIT/);
  for (const re of [/get_webview_window/, /\bis_visible\b/, /\bblock_on\b/, /\.lock\s*\(/]) {
    assert.doesNotMatch(text, re, `the sampler thread must not use ${re}`);
  }
  assert.match(text, /std::thread::Builder::new\(\)/, "the sampler has a thread of its own");
  const sysmon = read("crates/sysmon/Cargo.toml") + read("crates/sysmon/src/lib.rs");
  assert.doesNotMatch(sysmon.replace(/\/\/.*$/gm, ""), /\btauri\b/, "sysmon never touches the app");
});

test("guard: the mouse hook is installed in one place, only on request, and removed when not wanted", () => {
  const whole = read("src-tauri/src/inventory.rs");
  // The Windows module only (the same names are stubs elsewhere).
  const text = whole.slice(whole.indexOf('unsafe extern "system" fn hook('));
  assert.equal(
    (text.match(/SetWindowsHookExW\(\s*WH_MOUSE_LL/g) ?? []).length,
    1,
    "one place installs the mouse hook",
  );
  const sync = noComments(fnBody(text, "fn sync_clicks("));
  assert.match(sync, /SetWindowsHookExW\([\s\S]*WH_MOUSE_LL/, "the install is in sync_clicks");
  assert.match(sync, /CLICKS\.load/, "sync_clicks follows the CLICKS flag");
  assert.match(sync, /else if !want && !handle\.is_null\(\)/);
  assert.match(sync, /UnhookWindowsHookEx\(\*handle\)/, "and removes it when not wanted");
  // Asked for only on a change (no install/remove churn on every poll tick).
  const watch = noComments(fnBody(text, "pub fn watch_clicks("));
  assert.match(watch, /CLICKS\.swap\(on, Ordering::SeqCst\) == on/);
  assert.match(watch, /return;/);
  // Stopping the key hook clears the flag and quits the thread that unhooks the mouse hook.
  const unwatch = noComments(fnBody(text, "pub fn unwatch("));
  assert.match(unwatch, /CLICKS\.store\(false/);
  assert.match(unwatch, /WM_QUIT/);
  // The poll feeds it from the panel model, never from a constant.
  assert.match(whole, /game::watch_clicks\(lock\(&inv\.panel\)\.watches_clicks\(\)\)/);
});
