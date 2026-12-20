// RULES.md R-SITE-001: tests of scripts/check-site-update.mjs.
import assert from "node:assert/strict";
import { test } from "node:test";
import { isRelease, isUiFile, newestSection, siteCheck, windowsOf } from "./check-site-update.mjs";

test("a release PR is a new package.json version or a chore(release) title", () => {
  assert.equal(isRelease({ title: "chore(release): 1.0.3", baseVersion: "1.0.2", headVersion: "1.0.2" }), true);
  assert.equal(isRelease({ title: "fix: x", baseVersion: "1.0.2", headVersion: "1.0.3" }), true);
  assert.equal(isRelease({ title: "fix: x", baseVersion: "1.0.2", headVersion: "1.0.2" }), false);
});

test("svelte and css under src are UI files, the rest is not", () => {
  assert.ok(isUiFile("src/lib/ui/Card.svelte"));
  assert.ok(isUiFile("src/theme.css"));
  assert.ok(!isUiFile("src/lib/consent.ts"));
  assert.ok(!isUiFile("crates/domain/src/lib.rs"));
  assert.ok(!isUiFile("design/preview/mock/hud.ts"));
});

test("a release with a visual change and no site PR fails", () => {
  const v = siteCheck({ release: true, changed: ["src/Hud.svelte", "crates/a.rs"], windowsChanged: false, body: "Fixes", changelogSection: "### Fixed\n- x" });
  assert.equal(v.ok, false);
  assert.match(v.why, /src\/Hud\.svelte/);
});

test("the site PR in the PR body or in the new CHANGELOG section passes", () => {
  const base = { release: true, changed: ["src/theme.css"], windowsChanged: false };
  assert.equal(siteCheck({ ...base, body: "Summary\n\nSite: delehner/exiled-site#42\n" }).ok, true);
  assert.equal(siteCheck({ ...base, changelogSection: "1.0.3\n\nSite: delehner/exiled-site#7\n" }).ok, true);
  assert.equal(siteCheck({ ...base, body: "see the site PR" }).ok, false, "a vague mention is not a reference");
});

test("a change to the app's windows counts as visual", () => {
  assert.notEqual(windowsOf('{"app":{"windows":[{"label":"overlay","width":400}]}}'), windowsOf('{"app":{"windows":[{"label":"overlay","width":480}]}}'));
  assert.equal(windowsOf('{"version":"1.0.2","app":{"windows":[]}}'), windowsOf('{"version":"1.0.3","app":{"windows":[]}}'));
  assert.equal(siteCheck({ release: true, changed: ["src-tauri/tauri.conf.json"], windowsChanged: true }).ok, false);
});

test("not a release, or no visual change, passes", () => {
  assert.equal(siteCheck({ release: false, changed: ["src/App.svelte"], windowsChanged: false }).ok, true);
  assert.equal(siteCheck({ release: true, changed: ["crates/pricing/src/lib.rs", "src/lib/x.ts"], windowsChanged: false }).ok, true);
});

test("the newest CHANGELOG section is the first ## heading's", () => {
  const log = "# Changelog\n\n## [1.0.3]\nSite: delehner/exiled-site#9\n\n## [1.0.2]\nold\n";
  assert.match(newestSection(log), /^\[1\.0\.3\]/);
  assert.doesNotMatch(newestSection(log), /old/);
});
