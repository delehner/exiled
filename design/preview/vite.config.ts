import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { fileURLToPath } from "node:url";

const mock = (f: string) => fileURLToPath(new URL(`./mock/${f}.ts`, import.meta.url));

// `npx vite --config design/preview/vite.config.ts` → http://127.0.0.1:1430/design/preview/
export default defineConfig({
  root: fileURLToPath(new URL("../..", import.meta.url)),
  plugins: [svelte()],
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
