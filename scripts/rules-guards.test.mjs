// Static guards for the rules of RULES.md that live in code Linux CI cannot build or run
// (the Windows shell in src-tauri/, the Tauri config). Each test reads the sources; its name is
// the id RULES.md lists. Changing or removing one needs Denilson's authorization (RULES.md).
import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";
import { test } from "node:test";
import { ROOT } from "./check-rules.mjs";

const read = (f) => readFileSync(join(ROOT, f), "utf8");

/** Every file under `dir` (relative to the root) whose name ends in one of `exts`. */
function files(dir, exts) {
  const out = [];
  const walk = (d) => {
    for (const name of readdirSync(d)) {
      if (name === "node_modules" || name === "target" || name.startsWith(".")) continue;
      const p = join(d, name);
      if (statSync(p).isDirectory()) walk(p);
      else if (exts.some((e) => name.endsWith(e))) out.push(relative(ROOT, p).replaceAll("\\", "/"));
    }
  };
  if (existsSync(join(ROOT, dir))) walk(join(ROOT, dir));
  return out;
}

/** The text without comments: `//` lines and doc comments, and trailing ` // ...`. */
function code(text) {
  return text
    .split("\n")
    .filter((l) => !/^\s*(\/\/|\/\*|\*\s|\*\/|\*$)/.test(l))
    .map((l) => l.replace(/\s\/\/\s.*$/, ""))
    .join("\n");
}

/**
 * A Rust file without its test-only items: every `#[cfg(test)]` item is cut (`mod x;`, a
 * `mod x { ... }` block, a fn, a use), the code around it kept.
 */
export function withoutTests(text) {
  let out = text;
  for (;;) {
    const at = out.indexOf("#[cfg(test)]");
    if (at < 0) return out;
    let i = at + "#[cfg(test)]".length;
    // The item: up to its `;` or through its balanced `{ ... }`, whichever comes first.
    const semi = out.indexOf(";", i);
    const brace = out.indexOf("{", i);
    let end;
    if (brace < 0 || (semi >= 0 && semi < brace)) end = semi < 0 ? out.length : semi + 1;
    else {
      let depth = 0;
      end = out.length;
      for (let j = brace; j < out.length; j++) {
        if (out[j] === "{") depth++;
        else if (out[j] === "}" && --depth === 0) {
          end = j + 1;
          break;
        }
      }
    }
    out = out.slice(0, at) + out.slice(end);
  }
}

const RUST = [...files("src-tauri/src", [".rs"]), ...files("crates", [".rs"])].filter((f) => !f.includes("/tests/"));
const APP_CODE = [...RUST, ...files("src", [".ts", ".svelte", ".mjs"])];

/** [file, line] of every match of `re` in the code (comments and Rust tests left out). */
function hits(list, re) {
  const out = [];
  for (const f of list) {
    const lines = code(withoutTests(read(f))).split("\n");
    lines.forEach((l, i) => {
      if (re.test(l)) out.push(`${f}: ${l.trim()}`);
    });
  }
  return out;
}

function count(text, needle) {
  return text.split(needle).length - 1;
}

/** The fields of a Rust struct literal block `{ a: b, ... }` starting at `start`. */
function rustFields(text, start) {
  const open = text.indexOf("{", text.indexOf("Self {", start));
  let depth = 0;
  let end = open;
  for (let i = open; i < text.length; i++) {
    if (text[i] === "{") depth++;
    else if (text[i] === "}" && --depth === 0) {
      end = i;
      break;
    }
  }
  const fields = {};
  for (const m of text.slice(open + 1, end).matchAll(/^\s*(\w+):\s*(.+?),?\s*$/gm)) fields[m[1]] = m[2];
  return fields;
}

test("guard: SendInput is called once, in the capture's send_chord", () => {
  const found = hits(RUST, /\bSendInput\s*\(/);
  assert.equal(found.length, 1, `SendInput calls: ${found.join("\n")}`);
  assert.match(found[0], /^src-tauri\/src\/capture\.rs:/);
});

test("guard: Ctrl+C is sent only by the price check's capture, from one call per press", () => {
  const ctrlC = RUST.flatMap((f) => [...code(withoutTests(read(f))).matchAll(/send_chord\(\s*b'C'\s*\)/g)].map(() => f));
  assert.deepEqual(ctrlC, ["src-tauri/src/capture.rs"]);
  // The copy runs only inside capture::item_text, and item_text has one caller: the press.
  const callers = hits(RUST.filter((f) => f !== "src-tauri/src/capture.rs"), /capture::item_text\s*\(/);
  assert.equal(callers.length, 1, callers.join("\n"));
  const chords = hits(RUST, /\bsend_chord\s*\(/).filter((h) => !/fn send_chord/.test(h));
  for (const h of chords) assert.match(h, /^(src-tauri\/src\/(capture|vendor_hotkey)\.rs|crates\/hotkey\/src\/press\.rs):/, `send_chord outside the price check and vendor search: ${h}`);
});

test("guard: no mouse movement, clicks or other simulated input", () => {
  const found = hits(RUST, /\b(keybd_event|mouse_event|SetCursorPos|INPUT_MOUSE|MOUSEEVENTF_\w+|SendMessage\w*\s*\(|PostMessage[AW]?\s*\(|enigo|autopilot|rdev::simulate)/);
  assert.deepEqual(found, []);
  for (const f of files(".", ["Cargo.toml"])) assert.doesNotMatch(read(f), /^\s*(enigo|autopilot|rdev|inputbot|winput)\s*=/m, f);
});

test("guard: no screen capture and no OCR", () => {
  const found = hits(APP_CODE, /\b(BitBlt|StretchBlt|PrintWindow|GetDIBits|CreateCompatibleBitmap|GraphicsCapture\w*|DuplicateOutput|IDXGIOutputDuplication|getDisplayMedia|MediaOcr|OcrEngine|tesseract|Tesseract)\b/);
  assert.deepEqual(found, []);
  for (const f of files(".", ["Cargo.toml"])) assert.doesNotMatch(read(f), /^\s*(xcap|screenshots|scrap|windows-capture|captrs|leptess|tesseract\w*|ocrs|rusty-tesseract)\s*=/m, f);
  assert.doesNotMatch(read("package.json"), /tesseract|screenshot-desktop|ocr/i);
});

test("guard: no game memory reads or writes", () => {
  const found = hits(RUST, /\b(ReadProcessMemory|WriteProcessMemory|VirtualQueryEx|VirtualAllocEx|CreateRemoteThread|PROCESS_VM_READ|PROCESS_VM_WRITE|PROCESS_ALL_ACCESS)\b/);
  assert.deepEqual(found, []);
});

test("guard: every low-level hook is passive and passes every event on with CallNextHookEx", () => {
  const hooked = RUST.filter((f) => /SetWindowsHookEx/.test(code(read(f))));
  assert.ok(hooked.length > 0, "the inventory hooks moved: update this guard");
  for (const f of hooked) {
    const text = code(read(f));
    for (const m of text.matchAll(/extern\s+"system"\s+fn\s+(\w+)\s*\(/g)) {
      const open = text.indexOf("{", m.index);
      let depth = 0;
      let end = open;
      for (let i = open; i < text.length; i++) {
        if (text[i] === "{") depth++;
        else if (text[i] === "}" && --depth === 0) {
          end = i;
          break;
        }
      }
      const body = text.slice(open + 1, end);
      if (!/LRESULT/.test(text.slice(m.index, open))) continue;
      const tail = body.trim().split("\n").slice(-1)[0];
      assert.match(tail, /CallNextHookEx\s*\(/, `${f}: ${m[1]} must end by passing the event on`);
      assert.doesNotMatch(body, /\breturn\b/, `${f}: ${m[1]} must never return early (an event swallowed)`);
    }
    for (const kind of text.matchAll(/SetWindowsHookExW?\s*\(\s*(\w+)/g)) assert.match(kind[1], /^WH_(KEYBOARD_LL|MOUSE_LL)$/, `${f}: only low-level keyboard and mouse hooks`);
  }
});

test("guard: the overlay never takes focus from the game, except when opened from the tray", () => {
  assert.deepEqual(hits(RUST, /\b(SetForegroundWindow|SetFocus|BringWindowToTop|SetActiveWindow|AllowSetForegroundWindow)\s*\(/), []);
  const focus = hits(RUST, /\.set_focus\s*\(/);
  assert.equal(focus.length, 1, focus.join("\n"));
  const lib = code(read("src-tauri/src/lib.rs"));
  const at = lib.indexOf("fn show_from_tray");
  assert.ok(at >= 0, "show_from_tray is gone: update this guard");
  const end = lib.indexOf("\n}\n", at);
  assert.ok(end > at, "show_from_tray's end not found");
  assert.match(lib.slice(at, end), /\.set_focus\s*\(/, "the one set_focus is the tray's");
});

test("guard: no session cookie, no account login, no cookie store", () => {
  assert.deepEqual(hits(APP_CODE, /POESESSID|Set-Cookie|set_cookie|cookie_store|cookie_provider/i), []);
  for (const f of files(".", ["Cargo.toml"])) {
    for (const m of read(f).matchAll(/^\s*reqwest\s*=\s*(\{.*\})/gm)) assert.doesNotMatch(m[1], /cookies/, `${f}: reqwest without its cookie store`);
  }
});

test("guard: Client.txt is only read, never copied, written or truncated", () => {
  const log = [...files("crates/log_watcher/src", [".rs"]), "src-tauri/src/game_log.rs", "src-tauri/src/log_wake.rs"].filter((f) => existsSync(join(ROOT, f)));
  assert.deepEqual(hits(log, /\b(fs::copy|File::create|fs::write|\.write\(\s*true\s*\)|\.append\(\s*true\s*\)|\.truncate\(\s*true\s*\)|set_len\s*\(|fs::rename|fs::remove_file)\b/), []);
});

test("guard: prices come only from poe.ninja, poe2scout and the official trade site, never a server of ours", () => {
  const allowed = new Set(["poe.ninja", "poe2scout.com", "api.poe2scout.com", "www.pathofexile.com", "web.poecdn.com"]);
  for (const f of files("crates/pricing/src", [".rs"]).filter((f) => !f.endsWith("test_server.rs") && !f.includes("/tests"))) {
    const text = code(withoutTests(read(f)));
    for (const line of text.split("\n")) {
      for (const m of line.matchAll(/https?:\/\/([a-z0-9.-]+)/gi)) {
        const host = m[1].toLowerCase();
        // Our site only in the User-Agent's contact ("exiled/x (+https://...)").
        if (/\(\+https?:\/\//.test(line) && (host === "exiledoverlay.com" || host === "exiled.denilsonlehner.com")) continue;
        assert.ok(allowed.has(host), `${f}: ${host} is not a price source: ${line.trim()}`);
      }
    }
  }
});

test("guard: 1.0.2 defaults: game log, price on F2 and trade on; listings, Wealth and Start with Windows as decided", () => {
  const rs = read("src-tauri/src/settings.rs");
  const d = rustFields(rs, rs.indexOf("impl Default for Settings"));
  assert.equal(d.log_enabled, "true");
  assert.equal(d.hotkey_check_price, "true");
  assert.equal(d.trade_enabled, "true");
  assert.equal(d.copy_item, "true");
  assert.equal(d.hotkey_show_listings, "false");
  assert.equal(d.hotkey_update_wealth, "false");
  assert.equal(d.vendor_hotkey, "false");
  assert.equal(d.show_gear_values, "true");
  assert.equal(d.inventory_icons, "true");
  assert.equal(d.f2_opens, "F2Opens::Mini");
  const ts = read("src/lib/types.ts");
  const block = ts.slice(ts.indexOf("DEFAULT_SETTINGS"));
  for (const [k, v] of Object.entries({ log_enabled: "true", hotkey_check_price: "true", trade_enabled: "true", copy_item: "true", hotkey_update_wealth: "false", show_gear_values: "true" })) {
    assert.match(block, new RegExp(`\\b${k}: ${v},`), `src/lib/types.ts DEFAULT_SETTINGS.${k} must be ${v}`);
  }
});

test("guard: the 1.0.2 defaults migration runs once and turns on only its three settings", () => {
  const rs = code(read("src-tauri/src/settings.rs"));
  const at = rs.indexOf("pub fn migrate_defaults");
  assert.ok(at > 0, "Settings::migrate_defaults is gone");
  const end = rs.indexOf("\n    }\n", at);
  assert.ok(end > at, "migrate_defaults' end not found");
  const body = rs.slice(at, end);
  assert.match(body, /if self\.defaults_version >= DEFAULTS_VERSION \{\s*return false;/, "runs only below the current version");
  const assigned = [...body.matchAll(/self\.(\w+)\s*=\s*/g)].map((m) => m[1]).sort();
  assert.deepEqual(assigned, ["defaults_version", "hotkey_check_price", "log_enabled", "trade_enabled"]);
  assert.match(rs, /pub const DEFAULTS_VERSION: u32 = [1-9]\d*;/);
  assert.match(rs, /\.migrate_defaults\(\)/, "load runs the migration");
});

test("guard: telemetry and every assistant sharing setting are off by default", () => {
  const rs = read("src-tauri/src/settings.rs");
  const d = rustFields(rs, rs.indexOf("impl Default for Settings"));
  assert.equal(d.assistant_trade, "false");
  assert.equal(d.assistant_share_progress, "false");
  assert.equal(d.assistant_share_passives, "false");
  assert.equal(d.telemetry, "domain::TelemetryConsent::default()");
  assert.match(read("src/lib/types.ts"), /telemetry: \{ enabled: false, accepted_version: null, data_types: \[\]/);
});

test("guard: installing is never consent; telemetry waits for the click", () => {
  // The first-run screen sends nothing on its own: only the accept and the per-type save call
  // the consent commands, and only from a click handler.
  const screen = read("src/lib/ConsentScreen.svelte");
  for (const m of screen.matchAll(/invoke(?:<[^>]*>)?\(\s*"(\w+)"/g)) assert.match(m[1], /^(accept_telemetry_terms|turn_off_telemetry|open_legal_page|get_telemetry)$/, `ConsentScreen calls ${m[1]}`);
  const calls = [...screen.matchAll(/invoke(?:<[^>]*>)?\(\s*"(\w+)"/g)].map((m) => m[1]);
  assert.ok(calls.includes("accept_telemetry_terms"), "the screen's accept is the consent command");
  assert.doesNotMatch(screen, /onMount\([^)]*accept/s, "nothing is accepted on mount");
});

test("guard: the not-affiliated notice is in the README and in the UI", () => {
  assert.match(read("README.md"), /not affiliated with or endorsed by Grinding Gear Games/);
  assert.match(read("src/lib/i18n/locales/en.ts"), /"app\.notAffiliated": "Not affiliated with or endorsed by Grinding Gear Games\."/);
  assert.ok(files("src", [".svelte"]).some((f) => read(f).includes("app.notAffiliated")), "a screen shows app.notAffiliated");
});

test("guard: no credentials or API keys in the code", () => {
  const found = hits([...APP_CODE, ...files("src-tauri", [".json", ".toml"])], /sk-ant-[A-Za-z0-9_-]{8,}|AKIA[0-9A-Z]{16}|ghp_[A-Za-z0-9]{20,}|-----BEGIN [A-Z ]*PRIVATE KEY-----/);
  assert.deepEqual(found, []);
  const rs = read("src-tauri/src/settings.rs");
  assert.doesNotMatch(rs.slice(0, rs.indexOf("impl Default for Settings")), /\bpub (api_key|anthropic_key|key)\s*:/, "the API key lives in the OS keyring, never settings.json");
});

test("guard: the version is the same in every manifest and the versioning policy is written down", () => {
  const pkg = JSON.parse(read("package.json")).version;
  const conf = JSON.parse(read("src-tauri/tauri.conf.json")).version;
  const cargo = read("src-tauri/Cargo.toml").match(/^version\s*=\s*"([^"]+)"/m)?.[1];
  assert.match(pkg, /^\d+\.\d+\.\d+$/);
  assert.equal(conf ?? pkg, pkg, "tauri.conf.json");
  assert.equal(cargo, pkg, "src-tauri/Cargo.toml");
  for (const f of ["CLAUDE.md", "docs/release.md"]) {
    const t = read(f);
    assert.match(t, /MAJOR/, f);
    assert.match(t, /MINOR/, f);
    assert.match(t, /PATCH/, f);
    assert.match(t, /league/i, f);
  }
});

test("guard: the updater downloads only signed files over https from our site", () => {
  const conf = JSON.parse(read("src-tauri/tauri.conf.json"));
  const up = conf.plugins?.updater;
  assert.ok(up, "updater configured");
  assert.ok(up.pubkey && up.pubkey.length > 20, "a signing key is set");
  for (const e of up.endpoints) assert.match(e, /^https:\/\/(exiledoverlay\.com|exiled\.denilsonlehner\.com)\//, e);
});

test("guard: the inventory icons are drawn through domain::inventory::drawn with the badge on screen", () => {
  const inv = code(withoutTests(read("src-tauri/src/inventory.rs")));
  const at = inv.indexOf("fn draw(");
  assert.ok(at >= 0, "inventory::draw is gone: update this guard");
  const body = inv.slice(at, inv.indexOf("\n}\n", at));
  assert.match(body, /hud::badge_id\(/, "draw knows which press the badge on screen shows");
  assert.match(body, /remembered_icons\([^)]*\bbadge\b/, "draw hands the badge to remembered_icons");
  const r = inv.indexOf("fn remembered_icons(");
  assert.ok(r >= 0, "remembered_icons is gone: update this guard");
  assert.match(inv.slice(r, inv.indexOf("\n}\n", r)), /geo::drawn\(\s*\w+,\s*\w+,\s*badge,/, "the one-pill-per-item rule decides what is drawn");
});

test("guard: withoutTests cuts only test items, the code after them stays", () => {
  const src = "#[cfg(test)]\nmod test_server;\nconst URL: &str = \"https://x.example\";\n#[cfg(test)]\nmod tests {\n    fn a() { if b { c(); } }\n}\nfn after() {}\n";
  const out = withoutTests(src);
  assert.match(out, /const URL/);
  assert.match(out, /fn after/);
  assert.doesNotMatch(out, /test_server|fn a\(/);
});
