import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { fileURLToPath } from "node:url";
import { createHash } from "node:crypto";
import { mkdirSync, existsSync, readFileSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import type { Plugin } from "vite";

// Preview only: serves GGG's CDN icons the way the app's `get_icon` does (HTTPS web.poecdn.com
// only). Images are cached under ~/.cache/exiled-preview-icons, never in the repo or in dist.
const ICON_CACHE = join(homedir(), ".cache", "exiled-preview-icons");
function previewIcons(): Plugin {
  return {
    name: "exiled-preview-icons",
    configureServer(server) {
      server.middlewares.use("/__icon", async (req, res) => {
        try {
          const url = new URL(new URL(req.url ?? "", "http://x").searchParams.get("url") ?? "");
          if (url.protocol !== "https:" || url.host !== "web.poecdn.com" || url.username || url.port) throw new Error("host");
          mkdirSync(ICON_CACHE, { recursive: true });
          const file = join(ICON_CACHE, createHash("sha1").update(url.href).digest("hex") + ".img");
          if (!existsSync(file)) {
            const r = await fetch(url, { headers: { "user-agent": "exiled-preview" }, signal: AbortSignal.timeout(8000) });
            if (!r.ok) throw new Error(String(r.status));
            writeFileSync(file, Buffer.from(await r.arrayBuffer()));
          }
          res.setHeader("content-type", "image/png");
          res.end(readFileSync(file));
        } catch {
          res.statusCode = 404;
          res.end();
        }
      });
    },
  };
}

const mock = (f: string) => fileURLToPath(new URL(`./mock/${f}.ts`, import.meta.url));

// `npx vite --config design/preview/vite.config.ts` → http://127.0.0.1:1430/design/preview/
export default defineConfig({
  root: fileURLToPath(new URL("../..", import.meta.url)),
  plugins: [svelte(), previewIcons()],
  resolve: {
    alias: {
      "@tauri-apps/api/core": mock("core"),
      "@tauri-apps/api/event": mock("event"),
      "@tauri-apps/api/window": mock("window"),
      "@tauri-apps/api/app": mock("app"),
    },
  },
  server: { port: 1430, strictPort: true, host: "127.0.0.1" },
});
