import { mount } from "svelte";
import "./theme.css";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App.svelte";
import Launcher from "./Launcher.svelte";
import Hud from "./Hud.svelte";
import { setLocale } from "./lib/i18n/index.svelte";

// The system's language until the saved one arrives with the settings.
setLocale(null);

// One frontend, several windows: the overlay, the launcher button (src-tauri/src/overlay.rs)
// and the mini HUD's windows, one per view (src-tauri/src/hud.rs, `Surface`: hud, hud-toast,
// hud-icons, hud-guide, hud-pick), each drawing only its own views.
const target = document.getElementById("app")!;
const label = getCurrentWindow().label;
const isHud = label === "hud" || label.startsWith("hud-");
export default label === "launcher" ? mount(Launcher, { target }) : isHud ? mount(Hud, { target }) : mount(App, { target });
