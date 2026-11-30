// Design preview: the overlay in a browser with the Tauri API mocked.
// ?view=price|build|craft|craft-start|guide|upgrades|wealth|settings|agent|launcher
// &variant=visual (price|craft|build only): design proposal mockups, real components untouched
// &locale=en|pt-BR|es|ru|zh-CN|ja|ko|pseudo (pseudo: longer accented English, to find clipped text)
import { mount, tick } from "svelte";
import "../../src/theme.css";
import App from "../../src/App.svelte";
import Launcher from "../../src/Launcher.svelte";
import { navigate } from "../../src/lib/nav.svelte";
import { setLocale } from "../../src/lib/i18n/index.svelte";

const q = new URLSearchParams(location.search);
localStorage.setItem("exiled.preview", "1");

const view = q.get("view") ?? "price";
const locale = q.get("locale");
if (locale) setLocale(locale === "pseudo" ? "en" : locale, { pseudo: locale === "pseudo" });
mount(view === "launcher" ? Launcher : App, { target: document.getElementById("app")! });
await tick();
if (view === "craft-start") navigate({ view: "craft" });
else if (view === "craft") navigate({ view: "craft", target: { kind: "slot", slot: "Weapon 1" } });
else if (view === "upgrades") navigate({ view: "upgrades" });
else if (view !== "price" && view !== "launcher") navigate({ view: view as "build" | "guide" | "wealth" | "settings" | "agent" });

if (q.get("variant") === "visual" && (view === "price" || view === "craft" || view === "build")) {
  const { mountVisual } = await import("./visual/mount");
  await mountVisual(view);
}
