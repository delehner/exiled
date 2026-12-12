// Design lint (DESIGN.md, "Enforcement"): fails `npm run check` when a screen drifts off the v2
// visual standard in a way a script can see. Plain Node, no dependency. It checks src/**:
//
//   legacy-font-size  the old type scale (--fs-2xs, --fs-xs, --fs-sm) outside theme.css: use
//                     --fs-body / --fs-secondary (overlay) or --hud-fs / --hud-fs-sm (in game);
//   legacy-icon       an import of the old Icon.svelte: use LucideIcon (src/lib/ui/);
//   hard-coded-color  a hex, rgb(), rgba(), hsl() or hsla() colour outside theme.css: use a token;
//   glyph-icon        a Unicode glyph used as an icon (✓ ✕ ▲ ▼ ★ ⚒ ◈ → …) in a component: use
//                     LucideIcon. Comments are skipped; "×3" (a count) and ≈ · › – — are text.
//
//   node scripts/design-lint.mjs        prints each finding as file:line rule text, exits 1 on any
//
// ALLOWLIST below holds the legitimate exceptions of today, each with its reason. An entry
// matches a finding of its rule in its file whose trimmed line contains `line` (or matches it,
// when `line` is a RegExp); an entry that no longer
// matches anything is an error too, so the list only ever shrinks.
import { readdirSync, readFileSync } from "node:fs";
import { join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("..", import.meta.url));

/** @type {{ rule: string; file: string; line: string | RegExp; why: string }[]} */
export const ALLOWLIST = [
  {
    rule: "legacy-font-size",
    file: "src/lib/CraftIcon.svelte",
    line: "font-size: var(--fs-xs);",
    why: "a currency abbreviation drawn inside a 20 px flow-step glyph; it must stay small to fit the icon box",
  },
  {
    rule: "legacy-icon",
    file: "src/lib/ui/lucide.ts",
    line: 'import type { IconName } from "../Icon.svelte";',
    why: "type only: FROM_LEGACY maps every old icon name to its Lucide equivalent, so old callers draw Lucide",
  },
  {
    rule: "hard-coded-color",
    file: "src/lib/ui/UndoToast.svelte",
    line: "box-shadow: 0 10px 30px -6px #000;",
    why: "pure black drop shadow lifting the toast off the panel; not a palette colour",
  },
  {
    rule: "hard-coded-color",
    file: "src/lib/guide/Campaign.svelte",
    line: "border: 1px solid rgb(159 208 166 / 0.6);",
    why: "the .x-badge.good border (--good at 60%), as theme.css draws it; no token for it yet",
  },
  {
    rule: "hard-coded-color",
    file: "src/lib/guide/Campaign.svelte",
    line: "border-color: rgb(159 208 166 / 0.6);",
    why: "same .x-badge.good border on the done act ring",
  },
  {
    rule: "glyph-icon",
    file: "src/lib/ui/Chip.svelte",
    line: /^"[^"]+": "[a-z0-9-]+",$/,
    why: "the map that turns the old text glyphs of `glyph` into Lucide icons (the glyph is never drawn)",
  },
  {
    rule: "glyph-icon",
    file: "src/lib/CraftEffects.svelte",
    line: 'glyph="◈"',
    why: "Chip draws the glyph as its Lucide equivalent (diamond); switch to icon= when the file is touched",
  },
  {
    rule: "glyph-icon",
    file: "src/lib/CraftCompare.svelte",
    line: 'glyph={l.have ? "✓"',
    why: "Chip draws the glyph as its Lucide equivalent (check); switch to icon= when the file is touched",
  },
  {
    rule: "glyph-icon",
    file: "src/lib/CraftFlow.svelte",
    line: 'class="star"',
    why: "the wanted-mod star inline in a mod line, with screen-reader text; replace with the star icon when touched",
  },
  {
    rule: "glyph-icon",
    file: "src/lib/SlotGrid.svelte",
    line: 'const ARROWS: Record<Need, string> = { high: "▲▲▲"',
    why: "the need level of a slot tile (1-3 arrows, aria-hidden, the button's name says it); replace when touched",
  },
  {
    rule: "glyph-icon",
    file: "src/lib/StatBullet.svelte",
    line: "{fmt(current)} → {fmt(candidate)}",
    why: "'current → candidate' inside a sentence of numbers; replace with the arrow-right icon when touched",
  },
];

/** Files where the rules do not apply at all: the token source itself. */
const EXEMPT = new Set(["src/theme.css"]);

// Glyphs that read as icons. Not here: · › ‹ « » – — … ≈ ≥ ≤ (typography) and × followed by a
// digit or `{` (a count, "×10"); a lone × is a close icon.
const GLYPHS =
  /[\u2190-\u21FF\u2300-\u23FF\u25A0-\u25FF\u2600-\u27BF\u2B00-\u2BFF\u{1F300}-\u{1FAFF}ⓘℹ⊘⊗⊕⋮⋯]|×(?![\d{])/gu;
const LEGACY_FS = /--fs-(?:2xs|xs|sm)\b/g;
const COLOR = /(?<![\w&/#-])(?<!href=["'])#(?:[0-9a-fA-F]{8}|[0-9a-fA-F]{6}|[0-9a-fA-F]{3,4})\b|\b(?:rgba?|hsla?)\(/g;
const OLD_ICON = /(?:from\s+|import\s*\(\s*|import\s+)["'][^"']*(?<![\w-])Icon\.svelte["']/g;

function walk(dir, out = []) {
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    const p = join(dir, e.name);
    if (e.isDirectory()) walk(p, out);
    else if (/\.(svelte|ts|css)$/.test(e.name) && !/\.test\./.test(e.name)) out.push(p);
  }
  return out;
}

/** Blank out comments (keeping line breaks, so line numbers stay right). */
export function stripComments(src, kind) {
  const blank = (m) => m.replace(/[^\n]/g, " ");
  let s = src.replace(/<!--[\s\S]*?-->/g, blank).replace(/\/\*[\s\S]*?\*\//g, blank);
  // Line comments only in script (.ts, or a .svelte <script>): `//` after a line start or a
  // space, so "https://" inside a string stays.
  if (kind === "ts") return s.replace(/(^|[ \t])\/\/[^\n]*/g, (m, pre) => pre + blank(m.slice(pre.length)));
  if (kind === "svelte")
    return s.replace(/(<script\b[^>]*>)([\s\S]*?)(<\/script>)/g, (_, a, body, z) =>
      a + body.replace(/(^|[ \t])\/\/[^\n]*/g, (m, pre) => pre + blank(m.slice(pre.length))) + z,
    );
  return s;
}

export function lintSource(file, src) {
  const kind = file.endsWith(".svelte") ? "svelte" : file.endsWith(".ts") ? "ts" : "css";
  const code = stripComments(src, kind);
  const lines = code.split("\n");
  const raw = src.split("\n");
  const found = [];
  const scan = (rule, re, when = true) => {
    if (!when) return;
    lines.forEach((l, i) => {
      for (const m of l.matchAll(re)) found.push({ rule, file, line: i + 1, text: raw[i].trim(), hit: m[0] });
    });
  };
  scan("legacy-font-size", LEGACY_FS);
  scan("legacy-icon", OLD_ICON, kind !== "css");
  scan("hard-coded-color", COLOR);
  scan("glyph-icon", GLYPHS, kind === "svelte");
  // One finding per rule and line is enough to point at it.
  const seen = new Set();
  return found.filter((f) => {
    const k = `${f.rule}:${f.line}`;
    return seen.has(k) ? false : (seen.add(k), true);
  });
}

export function lint(files = walk(join(root, "src"))) {
  const findings = [];
  for (const abs of files) {
    const file = relative(root, abs).split(sep).join("/");
    if (EXEMPT.has(file)) continue;
    findings.push(...lintSource(file, readFileSync(abs, "utf8")));
  }
  const used = new Set();
  const errors = findings.filter((f) => {
    const i = ALLOWLIST.findIndex((a) => a.rule === f.rule && a.file === f.file && (a.line instanceof RegExp ? a.line.test(f.text) : f.text.includes(a.line)));
    if (i < 0) return true;
    used.add(i);
    return false;
  });
  const stale = ALLOWLIST.filter((_, i) => !used.has(i));
  return { errors, stale };
}

if (process.argv[1]?.replace(/\\/g, "/").endsWith("scripts/design-lint.mjs")) {
  const { errors, stale } = lint();
  for (const f of errors) console.error(`${f.file}:${f.line} ${f.rule} (${f.hit}): ${f.text}`);
  for (const a of stale) console.error(`scripts/design-lint.mjs: stale allowlist entry ${a.rule} ${a.file} "${a.line}": remove it`);
  if (errors.length || stale.length) {
    console.error(`design-lint: ${errors.length} finding(s), ${stale.length} stale allowlist entr(y/ies). See DESIGN.md.`);
    process.exit(1);
  }
  console.log("design-lint: ok");
}
