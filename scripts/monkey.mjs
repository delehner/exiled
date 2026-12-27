// Monkey test of the overlay (change inputs-monkey-hideout): opens every view of the design
// preview (design/preview, the Tauri API mocked, nothing reaches the game or the network) in
// headless Chromium and, for N seeded iterations per view, clicks random controls, types and
// pastes junk (unicode, emoji, very long text, negatives, 1e309, NaN), presses keys and
// resizes. It fails on:
//   - a console error, a Svelte dev warning or an uncaught exception;
//   - "NaN", "undefined" or "[object Object]" in the visible text;
//   - the page wider than the viewport (horizontal overflow);
//   - a numeric field holding anything but a number after it loses focus, or a value other
//     than the number it shows;
//   - the two-step confirm (ConfirmAction) not going back after Esc or Cancel.
//
//   npm run monkey                    seed 1, 60 iterations per view
//   MONKEY_SEED=7 MONKEY_ITER=200 npm run monkey
//   MONKEY_VIEWS=wealth,settings npm run monkey
//   MONKEY_OUT=dir                    screenshot of each failure there
//
// The same seed replays the same actions, so a failure reproduces with the seed it prints.
import { spawn } from "node:child_process";
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";

const root = fileURLToPath(new URL("..", import.meta.url));
const SEED = Number(process.env.MONKEY_SEED ?? 1) >>> 0;
const ITER = Number(process.env.MONKEY_ITER ?? 60);
const PORT = Number(process.env.MONKEY_PORT ?? 1431);
const OUT = process.env.MONKEY_OUT ?? "";
const ONLY = (process.env.MONKEY_VIEWS ?? "").split(",").filter(Boolean);

/** Every screen of the preview (design/preview/main.ts), each in a locale. */
const VIEWS = [
  // The 5-tab shell (change overlay-ia-personagem-hub). One group per redesign chunk: each chunk
  // adds its views only inside its own group.
  // ── chunk A: shell, character strip, Personagem (and the sub-screens) ──
  ["character", "view=character&gear=saved&locale=pt-BR"],
  ["character-build", "view=character&sub=build&gear=saved&locale=en"],
  ["character-gear", "view=character&sub=gear&gear=saved&undo=1&locale=pt-BR"],
  ["character-upgrades", "view=character&sub=upgrades&locale=es"],
  // Bounded waits (bounded.ts): the upgrades report still running, failed, or no context.
  ["character-planning", "view=character&gear=saved&upgrades=slow&locale=en"],
  ["character-plan-failed", "view=character&gear=saved&upgrades=fail&locale=pt-BR"],
  ["character-context-failed", "view=character&gear=saved&upgrades=ctxfail&locale=es"],
  ["character-upgrades-planning", "view=character&sub=upgrades&upgrades=slow&locale=en"],
  ["character-upgrades-failed", "view=character&sub=upgrades&upgrades=ctxfail&locale=pt-BR"],
  // Personagem with no character confirmed (change character-profiles): only the
  // "which character?" block, the picker's choices and the "new character" form.
  ["character-neutral", "view=character&gear=neutral&locale=pt-BR"],
  // "Quem é você?" with the character the log sees first (a profile, or one with no profile yet).
  ["character-seen", "view=character&gear=neutral&seen=1&locale=ru"],
  ["character-seen-new", "view=character&gear=neutral&seen=new&locale=pseudo"],
  // "Trocar personagem": select, archive (with "Desfazer"), switch.
  ["character-switch", "view=character&gear=saved&picker=1&locale=pt-BR"],
  // A running gear capture shows in Equip.
  ["character-capture", "view=character&sub=gear&gear=walk&locale=pt-BR"],
  ["character-both", "view=character&sub=gear&gear=both&locale=zh-CN"],
  // The one-click telemetry consent (change one-click-consent): first run, terms changed, long text.
  ["telemetry-ask", "view=character&gear=saved&telemetry=ask&locale=pt-BR"],
  ["consent-changed", "view=price&telemetry=changed&locale=en"],
  ["consent-pseudo", "view=price&telemetry=ask&locale=pseudo"],
  ["consent-ru", "view=settings&telemetry=ask&locale=ru"],
  // The old routes still open their place in Personagem.
  ["legacy-build", "view=build&gear=saved&locale=ko"],
  // Sub-screens: craft (from Equip. or Preço), the assistant (header "IA"), the loot filter.
  ["craft", "view=craft&locale=en"],
  ["craft-start", "view=craft-start&locale=pt-BR"],
  ["filter", "view=filter&locale=pt-BR"],
  ["agent", "view=agent&locale=ja"],
  // ── chunk B: Preço, Riqueza ──
  ["price", "view=price&locale=pt-BR"],
  ["price-filters", "view=price&panel=filters&locale=en"],
  ["listings", "view=price&panel=listings&locale=pt-BR"],
  ["buy", "view=price&panel=buy&locale=ru"],
  ["wealth", "view=wealth&gear=saved&locale=pt-BR"],
  ["wealth-en", "view=wealth&locale=en"],
  // Preço before the first F2 (with the recent items), a reopened recent item (its last-check
  // actions off), and Riqueza with no active character (only Liga).
  ["price-empty", "view=price&price=empty&locale=pt-BR"],
  ["price-stored", "view=price&price=stored&locale=es"],
  ["price-pseudo", "view=price&locale=pseudo"],
  ["wealth-neutral", "view=wealth&wealth=neutral&gear=neutral&locale=ru"],
  // ── chunk C: Guia, Ajustes ──
  ["guide", "view=guide&locale=pt-BR"],
  // The Guide tab with no confirmed character: the state, the picker, nothing checkable.
  ["guide-neutral", "view=guide&who=none&gear=neutral&locale=ja"],
  ["guide-off", "view=guide&guide=off&locale=en"],
  // In a map: the campaign is behind, the tab opens on Níveis da build.
  ["guide-map", "view=guide&guide=map&locale=ru"],
  ["settings", "view=settings&locale=pt-BR"],
  ["settings-pseudo", "view=settings&locale=pseudo"],
  ["settings-hotkeys", "view=settings&section=hotkeys&locale=pt-BR"],
  ["settings-ingame", "view=settings&section=ingame&locale=es"],
  ["settings-privacy", "view=settings&section=privacy&locale=ja"],
  ["settings-assistant", "view=settings&section=assistant&locale=ko"],
  ["settings-about", "view=settings&section=about&locale=zh-CN"],
  // ── sweep 1: Craft (chunk 1 of the v2 sweep adds its views here) ──
  // Craft in the v2 standard: the target as toggle rows, "Ajustes do plano" folded, the plans
  // as cards with the steps folded; the start tiles (last checked, build slot, custom).
  ["craft-v2", "view=craft&locale=pt-BR"],
  ["craft-v2-pseudo", "view=craft&locale=pseudo"],
  ["craft-start-v2", "view=craft-start&locale=ko"],
  // ── sweep 2: Preço internals, loot filter, in-game windows (chunk 2) ──
  // The search filters at 520 px (no sideways scroll), listings in another locale, kind actions,
  // the stack pin and the loot filter in long-text locales; the mini HUD's pill, toast and icons.
  ["price-filters-pseudo", "view=price&panel=filters&locale=pseudo"],
  ["listings-es", "view=price&panel=listings&locale=es"],
  ["price-gem", "view=price&item=gem&locale=ru"],
  ["price-omen", "view=price&item=omen&locale=pt-BR"],
  ["filter-pseudo", "view=filter&locale=pseudo"],
  ["hud-pill", "view=hud&hud=upgrade&locale=pt-BR"],
  ["hud-toast", "view=hud&hud=toast-fail&locale=ja"],
  ["hud-inventory", "view=hud&hud=inventory&locale=pt-BR"],
  ["hud-calibrate", "view=hud&hud=calibrate&locale=ko"],
  // "Which character?" in game after a login (change auto-reconfirm-character), and the strip
  // saying the question is open.
  ["hud-pick", "view=hud&hud=pick&locale=pt-BR"],
  ["hud-pick-pseudo", "view=hud&hud=pick&locale=pseudo"],
  ["character-ask", "view=character&gear=neutral&ask=1&locale=pt-BR"],
  // ── sweep 3: Personagem, Guia, Ajustes leftovers, IA (chunk 3) ──
  // Equip. with the build and the current gear (cost total, tiers, compare), the capture walk in
  // another language, the upgrades with Como/Vendedor, the terms rows, the IA screens, Guia levels.
  ["sweep3-equip-both", "view=character&sub=gear&gear=both&locale=pt-BR"],
  ["sweep3-capture", "view=character&sub=gear&gear=walk&locale=ru"],
  ["sweep3-capture-mismatch", "view=character&sub=gear&gear=mismatch&locale=en"],
  ["sweep3-upgrades", "view=character&sub=upgrades&gear=saved&locale=pt-BR"],
  ["sweep3-build", "view=character&sub=build&gear=saved&locale=zh-CN"],
  ["sweep3-terms", "view=character&gear=saved&telemetry=ask&locale=es"],
  ["sweep3-agent", "view=agent&locale=pt-BR"],
  ["sweep3-privacy", "view=settings&section=privacy&locale=pseudo"],
  ["sweep3-assistant", "view=settings&section=assistant&locale=pt-BR"],
  ["sweep3-guide-levels", "view=guide&guide=map&locale=pt-BR"],
  ["sweep3-guide-neutral", "view=guide&who=none&gear=neutral&locale=pt-BR"],
  ["sweep3-update", "view=character&gear=saved&update=available&locale=ja"],
  // ── outside the overlay window (unchanged by the redesign) ──
  ["launcher", "view=launcher&locale=pt-BR"],
  // The zone guide window (change guide-window): the pill and the vertical panel, locked and
  // unlocked; the monkey clicks its rows, Move and layout buttons.
  ["hud-guide", "view=hud&hud=guide-zone-full&locale=pt-BR"],
  ["hud-guide-vertical", "view=hud&hud=guide-zone-full&layout=vertical&locale=en"],
  ["hud-guide-unlocked", "view=hud&hud=guide-hub&layout=vertical&unlocked=1&locale=ru"],
  // States the site's guides capture (delehner/exiled-site, content/shots.js).
  ["hud-values", "view=hud&hud=values-on&locale=en"],
  // F10 with the inventory open: the icons and "Values: on" over them at once.
  ["hud-inventory-values", "view=hud&hud=inventory-values-on&locale=pt-BR"],
  // Another HUD window hears the same event and must draw nothing (change independent-overlay-windows).
  ["hud-other-window", "view=hud&hud=guide-zone-full&window=hud-icons&locale=en"],
  ["update-banner", "view=character&gear=saved&update=available&locale=pt-BR"],
  ["settings-about-uptodate", "view=settings&section=about&update=uptodate&locale=en"],
].filter(([name]) => ONLY.length === 0 || ONLY.includes(name));

// Junk for numeric fields and for text fields. Text fields never get "NaN" or "undefined":
// some echo what was typed (the assistant's prompt), which would trip the text check.
const NUMERIC_JUNK = ["0dsadasd", "NaN", "1e309", "-5", "-0", "Infinity", "12,5", "3.14159", "１２３", "٣", "9".repeat(400), "🙂", "  42  ", "+7", "0x1F", "1_000", "—"];
const TEXT_JUNK = ["🙂🔥💥", "ação ñ 中文 한국어 日本語", "x".repeat(600), "W".repeat(80), "-12", "1e309", "<b>hi</b>", "'; DROP TABLE x; --", "‮evil", "a\u0000b", "   "];
const KEYS = ["Tab", "Enter", "Escape", "ArrowDown", "ArrowUp", "Backspace", "Delete", "Space", "Home", "End", "Shift+Tab"];

/** mulberry32: a small seeded PRNG, so a run replays from its seed. */
function rng(seed) {
  let a = seed || 1;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function hash(text) {
  let h = 2166136261;
  for (const c of text) h = Math.imul(h ^ c.charCodeAt(0), 16777619);
  return h >>> 0;
}

async function startPreview() {
  const vite = spawn(process.execPath, [join(root, "node_modules/vite/bin/vite.js"), "--config", "design/preview/vite.config.ts", "--port", String(PORT), "--strictPort", "--bypass-lock"], {
    cwd: root,
    stdio: ["ignore", "pipe", "pipe"],
    detached: process.platform !== "win32",
  });
  let log = "";
  vite.stdout.on("data", (d) => (log += d));
  vite.stderr.on("data", (d) => (log += d));
  const url = `http://127.0.0.1:${PORT}/design/preview/`;
  for (let i = 0; i < 120; i++) {
    try {
      if ((await fetch(url)).ok) return { vite, url };
    } catch {}
    await new Promise((r) => setTimeout(r, 250));
  }
  stop(vite);
  throw new Error(`the preview did not start:\n${log}`);
}

function stop(vite) {
  try {
    if (process.platform === "win32") vite.kill();
    else process.kill(-vite.pid, "SIGTERM");
  } catch {}
}

/** The invariants, checked in the page. Returns a list of problems. */
function checkPage() {
  const problems = [];
  const text = document.body.innerText;
  for (const bad of [/\bNaN\b/, /\bundefined\b/, /\[object Object\]/]) {
    const m = text.match(bad);
    if (m) {
      const at = text.indexOf(m[0]);
      problems.push(`visible text has "${m[0]}": …${text.slice(Math.max(0, at - 40), at + 40).replace(/\s+/g, " ")}…`);
    }
  }
  const doc = document.documentElement;
  if (doc.scrollWidth > window.innerWidth + 1) {
    const wide = [...document.querySelectorAll("body *")]
      .filter((e) => e.getBoundingClientRect().right > window.innerWidth + 1 && e.getClientRects().length)
      .map((e) => `${e.tagName.toLowerCase()}${e.className && typeof e.className === "string" ? "." + e.className.trim().split(/\s+/).join(".") : ""}`)
      .slice(-3);
    problems.push(`page is ${doc.scrollWidth}px wide in a ${window.innerWidth}px viewport (${wide.join(", ")})`);
  }
  for (const input of document.querySelectorAll("input.num, input[type=number]")) {
    if (input === document.activeElement) continue;
    const v = input.value;
    if (v !== "" && !/^-?\d+([.,]\d+)?$/.test(v)) problems.push(`numeric field ${input.getAttribute("aria-label") ?? input.id ?? ""} holds "${v.slice(0, 40)}" after blur`);
    // The value the field holds (NumberField's data-value) must be the number it shows.
    const held = input.dataset.value;
    if (held !== undefined && /^-?\d+([.,]\d+)?$|^$/.test(v)) {
      const same = v === "" ? held === "" : held !== "" && Number(v.replace(",", ".")) === Number(held);
      if (!same) problems.push(`numeric field ${input.getAttribute("aria-label") ?? input.id ?? ""} shows "${v}" but holds ${held === "" ? "nothing" : held}`);
    }
  }
  return problems;
}

/** Visible, enabled controls the monkey may use, tagged so Playwright can find them. */
function tagTargets() {
  let n = 0;
  const visible = (e) => {
    const r = e.getBoundingClientRect();
    const s = getComputedStyle(e);
    return r.width > 0 && r.height > 0 && s.visibility !== "hidden" && s.display !== "none";
  };
  const out = { click: [], text: [], num: [], select: [] };
  for (const e of document.querySelectorAll("[data-monkey]")) e.removeAttribute("data-monkey");
  const tag = (e, kind) => {
    const id = `m${n++}`;
    e.setAttribute("data-monkey", id);
    out[kind].push(id);
  };
  for (const e of document.querySelectorAll("button, [role=button], summary, input[type=checkbox], input[type=radio], a:not([href^=http])")) {
    if (!e.disabled && visible(e) && !e.closest("fieldset:disabled")) tag(e, "click");
  }
  for (const e of document.querySelectorAll("input:not([type=checkbox]):not([type=radio]):not([type=file]), textarea")) {
    if (!e.disabled && !e.readOnly && visible(e)) tag(e, e.classList.contains("num") || e.type === "number" ? "num" : "text");
  }
  for (const e of document.querySelectorAll("select")) if (!e.disabled && visible(e)) tag(e, "select");
  return out;
}

const pick = (r, list) => list[Math.floor(r() * list.length)];

async function monkey(browser, base, [name, qs]) {
  const r = rng(SEED ^ hash(name));
  const failures = [];
  const log = [];
  const context = await browser.newContext({ viewport: { width: 520, height: 1100 }, permissions: ["clipboard-read", "clipboard-write"] });
  const page = await context.newPage();
  const fail = async (why) => {
    failures.push({ view: name, why, steps: log.slice(-6) });
    if (OUT) {
      mkdirSync(OUT, { recursive: true });
      await page.screenshot({ path: join(OUT, `${name}-${failures.length}.png`) }).catch(() => {});
    }
  };
  page.on("pageerror", (e) => void fail(`uncaught: ${e.message}`));
  page.on("console", (m) => {
    // Svelte's dev warnings (stale assignment, ownership, state outside an effect…) are bugs too.
    if (m.type() === "warning" && m.text().includes("[svelte]")) {
      void fail(`svelte warning: ${m.text().replace(/%c/g, "").split("\n").slice(0, 2).join(" ")}`);
      return;
    }
    if (m.type() !== "error") return;
    // The preview's icon proxy (design/preview/vite.config.ts) answers 404 when GGG's CDN is
    // out of reach (offline, CI); the app's own icons come from the backend instead.
    if (m.text().startsWith("Failed to load resource") && (m.location().url ?? "").includes("/__icon")) return;
    void fail(`console error: ${m.text()} ${m.location().url ?? ""}`);
  });
  page.on("dialog", (d) => void d.dismiss());
  await page.goto(`${base}?${qs}`);
  await page.waitForTimeout(1200);
  // The overlay is one page: any navigation after the first load (a form submitted without
  // preventDefault, a link) reloads it and loses what the player typed.
  let navigated = false;
  page.on("framenavigated", (f) => {
    if (f === page.mainFrame()) navigated = true;
  });

  for (let i = 0; i < ITER && failures.length === 0; i++) {
    const targets = await page.evaluate(tagTargets).catch(() => ({ click: [], text: [], num: [], select: [] }));
    const roll = r();
    try {
      if (roll < 0.4 && targets.click.length) {
        const id = pick(r, targets.click);
        log.push(`${i}: click ${await describe(page, id)}`);
        await page.locator(`[data-monkey="${id}"]`).click({ timeout: 1000, force: true });
      } else if (roll < 0.6 && targets.num.length) {
        const id = pick(r, targets.num);
        const junk = pick(r, NUMERIC_JUNK);
        const el = page.locator(`[data-monkey="${id}"]`);
        log.push(`${i}: type ${JSON.stringify(junk.slice(0, 30))} in number ${await describe(page, id)}`);
        await el.click({ timeout: 1000, force: true });
        if (r() < 0.5) await el.pressSequentially(junk.slice(0, 60), { timeout: 2000 });
        else await paste(page, junk);
        await page.keyboard.press(r() < 0.5 ? "Tab" : "Enter");
      } else if (roll < 0.72 && targets.text.length) {
        const id = pick(r, targets.text);
        const junk = pick(r, TEXT_JUNK);
        const el = page.locator(`[data-monkey="${id}"]`);
        log.push(`${i}: type ${JSON.stringify(junk.slice(0, 30))} in ${await describe(page, id)}`);
        await el.click({ timeout: 1000, force: true });
        if (r() < 0.5) await el.fill(junk, { timeout: 1000, force: true });
        else await paste(page, junk);
        if (r() < 0.5) await page.keyboard.press("Tab");
      } else if (roll < 0.78 && targets.select.length) {
        const id = pick(r, targets.select);
        const options = await page.locator(`[data-monkey="${id}"] option`).evaluateAll((os) => os.map((o) => o.value));
        if (options.length) {
          const v = pick(r, options);
          log.push(`${i}: select ${JSON.stringify(v)} in ${await describe(page, id)}`);
          await page.locator(`[data-monkey="${id}"]`).selectOption(v, { timeout: 1000, force: true });
        }
      } else if (roll < 0.92) {
        const key = pick(r, KEYS);
        log.push(`${i}: key ${key}`);
        await page.keyboard.press(key);
      } else {
        const width = 360 + Math.floor(r() * 560);
        log.push(`${i}: resize ${width}`);
        await page.setViewportSize({ width, height: 700 + Math.floor(r() * 500) });
      }
    } catch (e) {
      // A control that went away between listing and acting is fine; anything else is logged.
      if (!/detached|not attached|Timeout|outside of the viewport|not visible|intercepts pointer|not an HTMLInputElement|Element is not/.test(String(e))) {
        await fail(`action failed: ${String(e).split("\n")[0]}`);
      }
    }
    await page.waitForTimeout(40);
    if (navigated) {
      await fail(`the page navigated (reload or link) to ${page.url()}`);
      break;
    }
    const problems = await page.evaluate(checkPage).catch((e) => [`could not check the page: ${String(e).split("\n")[0]}`]);
    for (const p of problems) await fail(p);
  }
  if (failures.length === 0) failures.push(...(await confirmFlow(page, name)));
  await context.close();
  return failures;
}

/** The two-step confirm: Esc, ✕ and a click elsewhere go back without running the action. */
async function confirmFlow(page, name) {
  const asks = page.locator("[data-testid$=-ask]:visible:not([disabled])");
  if ((await asks.count()) === 0) return [];
  const failures = [];
  // An open tooltip or the undo toast (change overlay-ia-personagem-hub) may float over the confirm:
  // close them first, so they cannot take its clicks.
  await page.mouse.click(2, 2);
  await page.locator("[data-testid=undo-toast] button.close").click({ timeout: 1000 }).catch(() => {});
  const ask = asks.first();
  const testid = (await ask.getAttribute("data-testid")).replace(/-ask$/, "");
  const row = page.getByTestId(`${testid}-row`);
  for (const [how, cancel] of [
    ["Esc", () => page.keyboard.press("Escape")],
    ["Cancel", () => page.getByTestId(`${testid}-no`).click()],
    ["click elsewhere", () => page.mouse.click(2, 2)],
  ]) {
    await page.getByTestId(`${testid}-ask`).first().click({ timeout: 2000 }).catch(() => {});
    if ((await row.count()) === 0) {
      failures.push({ view: name, why: `confirm ${testid}: the first click did not ask`, steps: [] });
      break;
    }
    await cancel();
    await page.waitForTimeout(80);
    if ((await row.count()) !== 0) failures.push({ view: name, why: `confirm ${testid}: ${how} did not cancel`, steps: [] });
  }
  return failures;
}

async function describe(page, id) {
  return page
    .locator(`[data-monkey="${id}"]`)
    .evaluate((e) => `${e.tagName.toLowerCase()}[${(e.getAttribute("aria-label") ?? e.getAttribute("data-testid") ?? e.textContent ?? "").trim().slice(0, 30)}]`)
    .catch(() => id);
}

async function paste(page, text) {
  await page.evaluate((t) => navigator.clipboard.writeText(t), text);
  await page.keyboard.press("ControlOrMeta+V");
}

const { vite, url } = await startPreview();
let failures = [];
try {
  const browser = await chromium.launch();
  try {
    for (const view of VIEWS) {
      const found = await monkey(browser, url, view);
      console.log(`${found.length ? "FAIL" : "ok  "} ${view[0]}${found.length ? "" : ` (${ITER} actions)`}`);
      failures.push(...found);
    }
  } finally {
    await browser.close();
  }
} finally {
  stop(vite);
}

if (failures.length) {
  console.log(`\n${failures.length} problem(s), seed ${SEED} (replay: MONKEY_SEED=${SEED} MONKEY_ITER=${ITER} MONKEY_VIEWS=<view> npm run monkey)`);
  for (const f of failures) console.log(`\n[${f.view}] ${f.why}\n  ${f.steps.join("\n  ")}`);
  process.exit(1);
}
console.log(`\nmonkey: ${VIEWS.length} views × ${ITER} actions, seed ${SEED}, no problem found`);
