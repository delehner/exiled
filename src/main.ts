import { mount } from "svelte";
import "./theme.css";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App.svelte";
import Launcher from "./Launcher.svelte";
import Hud from "./Hud.svelte";
import { setLocale } from "./lib/i18n/index.svelte";

// The system's language until the saved one arrives with the settings.
setLocale(null);

// One frontend, three windows: the overlay, the launcher button (src-tauri/src/overlay.rs)
// and the mini HUD (src-tauri/src/hud.rs).
const target = document.getElementById("app")!;
const label = getCurrentWindow().label;
export default label === "launcher" ? mount(Launcher, { target }) : label === "hud" ? mount(Hud, { target }) : mount(App, { target });
