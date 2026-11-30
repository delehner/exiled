// Design preview: the overlay in a browser with the Tauri API mocked.
// ?view=price|build|craft|guide|upgrades|wealth|settings|agent|launcher
import { mount, tick } from "svelte";
import "../../src/theme.css";
import App from "../../src/App.svelte";
import Launcher from "../../src/Launcher.svelte";
import { navigate } from "../../src/lib/nav.svelte";

const q = new URLSearchParams(location.search);
localStorage.setItem("exiled.preview", "1");

const view = q.get("view") ?? "price";
mount(view === "launcher" ? Launcher : App, { target: document.getElementById("app")! });
await tick();
if (view === "craft") navigate({ view: "craft", target: { kind: "slot", slot: "Body Armour" } });
else if (view === "upgrades") navigate({ view: "upgrades" });
else if (view !== "price" && view !== "launcher") navigate({ view: view as "build" | "guide" | "wealth" | "settings" | "agent" });
