import { mount } from "svelte";
import "./theme.css";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App.svelte";
import Launcher from "./Launcher.svelte";
import Hud from "./Hud.svelte";
import { setLocale } from "./lib/i18n/index.svelte";
import { pageOf } from "./lib/hudWindows";

// The system's language until the saved one arrives with the settings.
setLocale(null);

// One frontend, several windows: the overlay, the launcher button (src-tauri/src/overlay.rs)
// and the mini HUD's windows, one per view (src/lib/hudWindows.ts), each drawing only its own
// views.
const target = document.getElementById("app")!;
const page = pageOf(getCurrentWindow().label);
export default page === "launcher" ? mount(Launcher, { target }) : page === "hud" ? mount(Hud, { target }) : mount(App, { target });
