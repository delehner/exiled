// Design preview: the overlay in a browser with the Tauri API mocked.
// ?view=price|build|craft|guide|upgrades|settings|agent  &theme=<id>
import { mount, tick } from "svelte";
import "../../src/theme.css";
import App from "../../src/App.svelte";
import { navigate } from "../../src/lib/nav.svelte";

const q = new URLSearchParams(location.search);
const theme = q.get("theme");
if (theme) document.documentElement.dataset.theme = theme;
localStorage.setItem("exiled.preview", "1");

mount(App, { target: document.getElementById("app")! });
await tick();
const view = q.get("view") ?? "price";
if (view === "craft") navigate({ view: "craft", target: { kind: "slot", slot: "Body Armour" } });
else if (view === "upgrades") navigate({ view: "upgrades" });
else if (view !== "price") navigate({ view: view as "build" | "guide" | "settings" | "agent" });
