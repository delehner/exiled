import { mount } from "svelte";
import "./theme.css";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App.svelte";
import Launcher from "./Launcher.svelte";
import { setLocale } from "./lib/i18n/index.svelte";

// The system's language until the saved one arrives with the settings.
setLocale(null);

// One frontend, two windows: the overlay and the launcher button (src-tauri/src/overlay.rs).
const target = document.getElementById("app")!;
export default getCurrentWindow().label === "launcher" ? mount(Launcher, { target }) : mount(App, { target });
