// Design preview: the overlay in a browser with the Tauri API mocked.
// ?view=character|price|guide|wealth|settings (the 5 tabs, change overlay-ia-personagem-hub)
//   |craft|craft-start|agent|filter (sub-screens) |launcher|hud; the old build|upgrades still work
// &sub=summary|build|gear|upgrades (view=character) &section=general|hotkeys|… (view=settings)
// &step=<id> (view=guide) &undo=1 (shows the "Desfazer" toast)
// &picker=1 (view=character: the "Trocar personagem" switcher) &seen=1|new (with &gear=neutral: the
//   character the log sees) &telemetry=ask (the first-run one-click consent screen; off otherwise)
//   |changed (the consent screen after the terms changed under an older consent)|on
// &window=hud|hud-toast|hud-icons|hud-guide|hud-pick (view=hud: which HUD window the page stands for;
//   by default the view's own, as in the app)
// &hud=upgrade|same|worse|stack|loading|noprice|toast|toast-fail|inventory|inventory-values-on|calibrate (view=hud: the mini
//   HUD at its real size; the pill is drawn in the top-left corner at its own size, as in the app)
// &layout=vertical &unlocked=1 (a guide pill: the vertical panel, unlocked to move)
// &state=selected (the hotkey only selected the item) &panel=filters|listings|buy (item view)
// &locale=en|pt-BR|es|ru|zh-CN|ja|ko|pseudo (pseudo: longer accented English, to find clipped text)
import { mount, tick } from "svelte";
import "../../src/theme.css";
import App from "../../src/App.svelte";
import Launcher from "../../src/Launcher.svelte";
import Hud from "../../src/Hud.svelte";
import { COMMANDS } from "./mock/fixtures";
import { extendBounded, extend as extendCharacter } from "./mock/chunk-character";
import { extend as extendPriceWealth } from "./mock/chunk-priceWealth";
import { extend as extendGuideSettings } from "./mock/chunk-guideSettings";
import { extend as extendSweepCraft } from "./mock/sweep-craft";
import { extend as extendSweepPrice } from "./mock/sweep-price";
import { extend as extendSweepRest } from "./mock/sweep-rest";
import { hudFixture } from "./mock/hud";
import type { HudShown } from "../../src/lib/types";
import { mockEmit } from "./mock/event";
import { previewWindow } from "./mock/window";
import { HUD_WINDOW_OF, pageOf } from "../../src/lib/hudWindows";
import { navigate, CHARACTER_TABS, type CharacterTab, type SettingsSection } from "../../src/lib/nav.svelte";
import { offerUndo } from "../../src/lib/undo.svelte";
import { hub, loadListings } from "../../src/lib/itemHubStore.svelte";
import { setLocale } from "../../src/lib/i18n/index.svelte";
import { picker } from "../../src/lib/pickerState.svelte";

const q = new URLSearchParams(location.search);
localStorage.setItem("exiled.preview", "1");
// The first-run consent screen shows only when asked for, so the other screens stay as they are.
if (q.get("telemetry") === "ask") localStorage.removeItem("exiled.telemetry.asked");
else localStorage.setItem("exiled.telemetry.asked", "1");

const view = q.get("view") ?? "price";
// Each redesign chunk's own mocks (change overlay-ia-personagem-hub): mock/chunk-*.ts.
extendCharacter(COMMANDS, q);
extendPriceWealth(COMMANDS, q);
extendGuideSettings(COMMANDS, q);
extendSweepCraft(COMMANDS, q);
extendSweepPrice(COMMANDS, q);
extendSweepRest(COMMANDS, q);
extendBounded(COMMANDS, q);
const locale = q.get("locale");
if (locale) setLocale(locale === "pseudo" ? "en" : locale, { pseudo: locale === "pseudo" });
if (view === "hud") {
  // As in the app (src/main.ts, change independent-overlay-windows): the view is drawn by its own
  // window (its label from src/lib/hudWindows.ts, the event names it) running the HUD page.
  // `&window=<label>` stands for another HUD window, which must draw nothing of it.
  const shown = hudFixture(q.get("hud"), locale === "pseudo" ? "en" : locale);
  const own = HUD_WINDOW_OF[shown.view.kind as keyof typeof HUD_WINDOW_OF];
  previewWindow.label = q.get("window") ?? own;
  COMMANDS.get_hud = previewWindow.label === own ? { ...shown, window: own } : null;
}
if (view === "hud") COMMANDS.hud_fit = null;
// The guide window (change `guide-window`): `&layout=vertical` and `&unlocked=1`; its Move
// and layout buttons answer as Rust does (the same pill redrawn, or a new pill).
// The Guide tab with no confirmed character (change `guide-window`): `&who=none`.
if (q.get("who") === "none" && COMMANDS.get_active_guide) {
  const g = structuredClone(COMMANDS.get_active_guide) as { campaign: { character_known: boolean } };
  g.campaign.character_known = false;
  COMMANDS.get_active_guide = g;
}
if (view === "hud" && COMMANDS.get_hud && (COMMANDS.get_hud as { view: { kind: string } }).view.kind === "guide") {
  const shown = COMMANDS.get_hud as { view: Record<string, unknown>; locale: string | null };
  shown.view = { ...shown.view, layout: q.get("layout") === "vertical" ? "vertical" : "horizontal", unlocked: q.get("unlocked") === "1" };
  COMMANDS.hud_guide_unlock = (args: unknown) => {
    shown.view = { ...shown.view, unlocked: Boolean((args as { unlocked?: boolean })?.unlocked) };
    mockEmit("hud", structuredClone(shown));
    return true;
  };
  COMMANDS.hud_guide_layout = (args: unknown) => {
    const layout = (args as { layout?: string })?.layout === "vertical" ? "vertical" : "horizontal";
    shown.view = { ...shown.view, id: Number(shown.view.id) + 100, layout };
    mockEmit("hud", structuredClone(shown));
    return true;
  };
}
// The inventory icons over a stand-in of the game's grid (preview only: the real window is transparent).
// The window is 12 × 14.65 cells: the equipment (9.65 cells) above the 5 rows of the grid.
// `&backdrop=<url>` puts a local capture of the panel behind it instead (never committed).
if (view === "hud" && q.get("hud")?.startsWith("inventory"))
  document.documentElement.style.background = q.get("backdrop")
    ? `url(${JSON.stringify(q.get("backdrop"))}) 0 0 / 100% 100% no-repeat, #13100d`
    : "repeating-linear-gradient(90deg, #3a3026 0 1px, transparent 1px calc(100% / 12)) 0 100% / 100% calc(100% * 5 / 14.65) no-repeat, repeating-linear-gradient(0deg, #3a3026 0 1px, transparent 1px calc(100% / 5)) 0 100% / 100% calc(100% * 5 / 14.65) no-repeat, #13100d";
// The page of the window, chosen as the app does (src/main.ts).
const page = view === "launcher" ? "launcher" : view === "hud" ? pageOf(previewWindow.label) : "overlay";
mount(page === "launcher" ? Launcher : page === "hud" ? Hud : App, { target: document.getElementById("app")! });
await tick();
// The view's event, heard by every window as in the app: only its own window draws it.
if (view === "hud") {
  const shown = (COMMANDS.get_hud as HudShown | null) ?? hudFixture(q.get("hud"), locale === "pseudo" ? "en" : locale);
  mockEmit("hud", structuredClone({ ...shown, window: HUD_WINDOW_OF[shown.view.kind as keyof typeof HUD_WINDOW_OF] }));
}
if (view === "craft-start") navigate({ view: "craft" });
else if (view === "craft") navigate({ view: "craft", target: { kind: "slot", slot: "Weapon 1" } });
else if (view === "upgrades") navigate({ view: "upgrades" });
else if (view === "filter") navigate({ view: "filter" });
else if (view === "character") {
  const sub = q.get("sub") as CharacterTab | null;
  navigate({ view: "character", ...(sub && CHARACTER_TABS.includes(sub) ? { tab: sub } : {}) });
  if (q.get("picker") === "1") picker.open = true;
} else if (view === "settings") {
  const section = q.get("section") as SettingsSection | null;
  navigate({ view: "settings", ...(section ? { section } : {}) });
} else if (view === "guide") {
  const step = q.get("step");
  navigate({ view: "guide", ...(step ? { stepId: step } : {}) });
} else if (view !== "price" && view !== "launcher" && view !== "hud") navigate({ view: view as "build" | "guide" | "wealth" | "settings" | "agent" });
// The undo toast (preview only): an offer whose undo does nothing but close it.
if (q.get("undo") === "1" && view !== "launcher" && view !== "hud") offerUndo("Pierce", () => {}, { icon: "trash-2", ms: 600_000 });

const panel = q.get("panel");
if (view === "price" && panel === "filters") hub.panel = "filters";
else if (view === "price" && (panel === "listings" || panel === "buy")) await loadListings(panel);
