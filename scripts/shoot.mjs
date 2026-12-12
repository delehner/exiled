// Screenshots of the design preview (design/preview, the Tauri API mocked) at the overlay's real
// width, for showing a new or changed screen (DESIGN.md, "Showing your work"). Each shot grows the
// page to its full scroll height, so the whole screen is in one image.
//
//   node scripts/shoot.mjs <outdir> <name>='<query>' [...]
//   node scripts/shoot.mjs ~/.cache/shots price='view=price&locale=pt-BR' hud='view=hud&hud=upgrade'
//
// <query> is the preview's query string (see the header of design/preview/main.ts); append
// `#<css selector>|<css selector>` to click those first. Env: SHOT_W (520), SHOT_H (900),
// SHOT_PORT (1499).
import { spawn } from "node:child_process";
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";

const root = fileURLToPath(new URL("..", import.meta.url));
const [out, ...pairs] = process.argv.slice(2);
if (!out || !pairs.length || pairs.some((p) => !p.includes("="))) {
  console.error("usage: node scripts/shoot.mjs <outdir> <name>='<query>' [...]");
  process.exit(2);
}
const W = Number(process.env.SHOT_W ?? 520);
const H = Number(process.env.SHOT_H ?? 900);
const PORT = Number(process.env.SHOT_PORT ?? 1499);
const shots = pairs.map((p) => [p.slice(0, p.indexOf("=")), p.slice(p.indexOf("=") + 1)]);
mkdirSync(out, { recursive: true });

const vite = spawn(
  process.execPath,
  [join(root, "node_modules/vite/bin/vite.js"), "--config", "design/preview/vite.config.ts", "--port", String(PORT), "--strictPort"],
  { cwd: root, stdio: "ignore", detached: process.platform !== "win32" },
);
const url = `http://127.0.0.1:${PORT}/design/preview/`;
let up = false;
for (let i = 0; i < 120 && !up; i++) {
  try {
    up = (await fetch(url)).ok;
  } catch {}
  if (!up) await new Promise((r) => setTimeout(r, 250));
}

let failed = !up;
const browser = up ? await chromium.launch() : null;
try {
  for (const [name, qs] of up ? shots : []) {
    const [q, act] = qs.split("#");
    const ctx = await browser.newContext({ viewport: { width: W, height: H }, deviceScaleFactor: 1 });
    const page = await ctx.newPage();
    page.on("pageerror", (e) => {
      failed = true;
      console.error(name, "page error:", e.message);
    });
    await page.goto(`${url}?${q}`);
    await page.waitForTimeout(1500);
    for (const sel of act ? act.split("|") : []) {
      await page.locator(sel).first().click().catch(() => ((failed = true), console.error(name, "click failed:", sel)));
      await page.waitForTimeout(700);
    }
    // Grow the viewport by what the tallest scrolling panel hides, so the shot shows all of it.
    const extra = await page.evaluate(() => {
      let m = 0;
      for (const el of document.querySelectorAll("*")) {
        const s = getComputedStyle(el);
        if (/(auto|scroll)/.test(s.overflowY) && el.scrollHeight > el.clientHeight + 2) m = Math.max(m, el.scrollHeight - el.clientHeight);
      }
      return m;
    });
    if (extra > 0) {
      await page.setViewportSize({ width: W, height: H + extra });
      await page.waitForTimeout(400);
    }
    await page.screenshot({ path: join(out, `${name}.png`), fullPage: true });
    console.log("shot", join(out, `${name}.png`));
    await ctx.close();
  }
} finally {
  await browser?.close();
  if (process.platform === "win32") vite.kill();
  else process.kill(-vite.pid, "SIGTERM");
}
if (!up) console.error(`design preview did not start on ${url}`);
process.exit(failed ? 1 : 0);
