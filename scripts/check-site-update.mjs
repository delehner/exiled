#!/usr/bin/env node
// RULES.md R-SITE-001: a release with a visual change ships with the site updated.
//
//   PR_TITLE=... PR_BODY=... node scripts/check-site-update.mjs <base sha> <head sha>
//
// A release PR is one whose head sets a new version in package.json, or whose title starts
// with `chore(release)`. For a release PR, when a UI file changed since the last tag
// (src/**/*.svelte, src/**/*.css, the windows of src-tauri/tauri.conf.json), the PR body or
// the new CHANGELOG section must name the site's PR as `Site: delehner/exiled-site#<n>`.
// Self-contained: Node 18+ and git.

import { execFileSync } from "node:child_process";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
export const SITE_REF = /^\s*Site:\s*delehner\/exiled-site#\d+\b/m;

/** Whether `file` is a UI file whose change is visual (tauri.conf.json is checked apart). */
export function isUiFile(file) {
  return /^src\/.*\.(svelte|css)$/.test(file);
}

/** The windows of a tauri.conf.json text (null when unreadable). */
export function windowsOf(conf) {
  try {
    return JSON.stringify(JSON.parse(conf)?.app?.windows ?? null);
  } catch {
    return null;
  }
}

/** Whether the PR is a release: a new package.json version at its head, or its title. */
export function isRelease({ title = "", baseVersion, headVersion }) {
  return /^chore\(release\)/.test(title.trim()) || (Boolean(headVersion) && headVersion !== baseVersion);
}

/** The first `## ` section of a CHANGELOG (the new release's). */
export function newestSection(changelog) {
  const parts = (changelog ?? "").split(/^## /m);
  return parts.length > 1 ? parts[1] : "";
}

/**
 * The verdict: { ok, why }. `changed` = files changed since the last tag; `windowsChanged` =
 * tauri.conf.json's windows differ from the last tag.
 */
export function siteCheck({ release, changed, windowsChanged, body = "", changelogSection = "" }) {
  if (!release) return { ok: true, why: "not a release PR" };
  const ui = changed.filter(isUiFile);
  if (windowsChanged) ui.push("src-tauri/tauri.conf.json (windows)");
  if (ui.length === 0) return { ok: true, why: "no visual change since the last tag" };
  if (SITE_REF.test(body) || SITE_REF.test(changelogSection)) return { ok: true, why: "the site PR is referenced" };
  return {
    ok: false,
    why:
      `visual change since the last tag (${ui.slice(0, 5).join(", ")}${ui.length > 5 ? `, +${ui.length - 5}` : ""}) ` +
      "and no `Site: delehner/exiled-site#<n>` line in the PR body or the new CHANGELOG section (RULES.md R-SITE-001)",
  };
}

function git(args) {
  return execFileSync("git", args, { cwd: ROOT, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"], maxBuffer: 64 << 20 });
}
const show = (rev, path) => {
  try {
    return git(["show", `${rev}:${path}`]);
  } catch {
    return null;
  }
};
const version = (rev) => {
  try {
    return JSON.parse(show(rev, "package.json") ?? "").version;
  } catch {
    return undefined;
  }
};

function main([base, head]) {
  if (!base || !head) {
    console.error("usage: check-site-update.mjs <base> <head>");
    return 2;
  }
  const release = isRelease({ title: process.env.PR_TITLE ?? "", baseVersion: version(base), headVersion: version(head) });
  let tag = null;
  try {
    tag = git(["describe", "--tags", "--abbrev=0", "--match", "v*", base]).trim();
  } catch {}
  const from = tag ?? base;
  const changed = git(["diff", "--name-only", `${from}..${head}`]).split("\n").filter(Boolean);
  const windowsChanged = windowsOf(show(from, "src-tauri/tauri.conf.json")) !== windowsOf(show(head, "src-tauri/tauri.conf.json"));
  const verdict = siteCheck({
    release,
    changed,
    windowsChanged,
    body: process.env.PR_BODY ?? "",
    changelogSection: newestSection(show(head, "CHANGELOG.md")),
  });
  if (verdict.ok) {
    console.log(`R-SITE-001: ok (${verdict.why}; since ${tag ?? "the base"})`);
    return 0;
  }
  console.error(`::error::R-SITE-001: ${verdict.why}`);
  return 1;
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  process.exit(main(process.argv.slice(2)));
}
