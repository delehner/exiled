// Design preview: the overlay in a browser with the Tauri API mocked.
// ?view=price|build|craft|craft-start|guide|upgrades|filter|wealth|settings|agent|launcher|hud
// &hud=upgrade|same|worse|stack|loading|noprice|toast|toast-fail|inventory|calibrate (view=hud: the mini
//   HUD at its real size; the pill is drawn in the top-left corner at its own size, as in the app)
// &state=selected (the hotkey only selected the item) &panel=filters|listings|buy (item view)
// &locale=en|pt-BR|es|ru|zh-CN|ja|ko|pseudo (pseudo: longer accented English, to find clipped text)
import { mount, tick } from "svelte";
import "../../src/theme.css";
import App from "../../src/App.svelte";
import Launcher from "../../src/Launcher.svelte";
import Hud from "../../src/Hud.svelte";
import { COMMANDS } from "./mock/fixtures";
import { hudFixture } from "./mock/hud";
import { navigate } from "../../src/lib/nav.svelte";
import { hub, loadListings } from "../../src/lib/itemHubStore.svelte";
import { setLocale } from "../../src/lib/i18n/index.svelte";

const q = new URLSearchParams(location.search);
localStorage.setItem("exiled.preview", "1");

const view = q.get("view") ?? "price";
const locale = q.get("locale");
if (locale) setLocale(locale === "pseudo" ? "en" : locale, { pseudo: locale === "pseudo" });
if (view === "hud") COMMANDS.get_hud = hudFixture(q.get("hud"), locale === "pseudo" ? "en" : locale);
if (view === "hud") COMMANDS.hud_fit = null;
// The inventory icons over a stand-in of the game's grid (preview only: the real window is transparent).
// The window is 12 × 14.65 cells: the equipment (9.65 cells) above the 5 rows of the grid.
// `&backdrop=<url>` puts a local capture of the panel behind it instead (never committed).
if (view === "hud" && q.get("hud") === "inventory")
  document.documentElement.style.background = q.get("backdrop")
    ? `url(${JSON.stringify(q.get("backdrop"))}) 0 0 / 100% 100% no-repeat, #13100d`
    : "repeating-linear-gradient(90deg, #3a3026 0 1px, transparent 1px calc(100% / 12)) 0 100% / 100% calc(100% * 5 / 14.65) no-repeat, repeating-linear-gradient(0deg, #3a3026 0 1px, transparent 1px calc(100% / 5)) 0 100% / 100% calc(100% * 5 / 14.65) no-repeat, #13100d";
mount(view === "launcher" ? Launcher : view === "hud" ? Hud : App, { target: document.getElementById("app")! });
await tick();
if (view === "craft-start") navigate({ view: "craft" });
else if (view === "craft") navigate({ view: "craft", target: { kind: "slot", slot: "Weapon 1" } });
else if (view === "upgrades") navigate({ view: "upgrades" });
else if (view === "filter") navigate({ view: "filter" });
else if (view !== "price" && view !== "launcher" && view !== "hud") navigate({ view: view as "build" | "guide" | "wealth" | "settings" | "agent" });

const panel = q.get("panel");
if (view === "price" && panel === "filters") hub.panel = "filters";
else if (view === "price" && (panel === "listings" || panel === "buy")) await loadListings(panel);
