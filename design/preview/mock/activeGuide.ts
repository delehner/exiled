// The active guide's states for the preview (change `active-guide`):
// ?view=hud&hud=guide-zone|guide-town|guide-level|guide-reward|guide-trial|guide-side|guide-waypoint|guide-idle|guide-map|guide-content
// and the Guide tab's campaign step (`get_active_guide`, made-up progress in act 1).
// The highlights come from the real data (crates/guide/data), sorted as `guide::active`
// sorts them: not done first, then by priority (change `guide-full-highlights`).
import type { GuidePrompt, GuideState, HighlightView } from "../../../src/lib/activeGuide";
import type { HudView } from "../../../src/lib/types";
import campaignData from "../../../crates/guide/data/campaign.json";
import mapsData from "../../../crates/guide/data/maps.json";

type Raw = { id: string; kind: HighlightView["kind"]; priority: number; text: Record<string, string> };
// The Early Access interludes (`legacy: true`) are never loaded, as in the app.
const zones = campaignData.zones.filter((z) => !(z as { legacy?: boolean }).legacy);
const places: { area: string; highlights: Raw[] }[] = [...zones, ...mapsData.maps, ...mapsData.content] as never;

/** The highlights of `area`, with `done` the ids already done. */
export function highlightsOf(area: string, done: string[] = []): HighlightView[] {
  const raw = places.find((p) => p.area === area)?.highlights ?? [];
  return raw
    .map((h, i) => ({ id: h.id, kind: h.kind, priority: h.priority, text: h.text, done: done.includes(h.id), i }))
    .sort((a, b) => Number(a.done) - Number(b.done) || a.priority - b.priority || a.i - b.i)
    .map(({ i: _i, ...h }) => h);
}

type Draft = Omit<GuidePrompt, "highlights"> & { highlights?: HighlightView[] };
const pill = (id: number, prompt: Draft): HudView => ({ kind: "guide", id, prompt: { highlights: [], ...prompt } });

export const GUIDE_VIEWS: Record<string, HudView> = {
  "guide-zone": pill(11, {
    key: "zone:grelwood",
    category: "zone",
    guide: true,
    body: { kind: "zone", area: "The Grelwood", act: 1, task: { kind: "boss", name: "The Brambleghast" }, waypoint: true, next: "The Red Vale" },
    highlights: highlightsOf("The Grelwood"),
  }),
  // The test20 zone: Clearfell with everything, Mud Burrow already entered (ticked).
  "guide-zone-full": pill(21, {
    key: "zone:clearfell",
    category: "zone",
    guide: true,
    body: { kind: "zone", area: "Clearfell", act: 1, task: { kind: "boss", name: "Beira of the Rotten Pack" }, waypoint: true, next: "The Grelwood" },
    highlights: highlightsOf("Clearfell", ["clearfell:side"]),
  }),
  "guide-hub": pill(22, {
    key: "zone:cemetery of the eternals",
    category: "zone",
    guide: true,
    body: { kind: "zone", area: "Cemetery of the Eternals", act: 1, task: { kind: "boss", name: "Lachlann of Endless Lament" }, waypoint: true, next: "Tomb of the Consort" },
    highlights: highlightsOf("Cemetery of the Eternals"),
  }),
  "guide-town": pill(12, {
    key: "town:grim tangle",
    category: "zone",
    guide: true,
    body: { kind: "town", area: "Clearfell Encampment", next: "The Grim Tangle" },
    highlights: highlightsOf("Clearfell Encampment"),
  }),
  "guide-level": pill(13, { key: "level:12", category: "level", guide: true, body: { kind: "level_up", level: 12, points: 1, gems: ["Lightning Arrow"] } }),
  "guide-reward": pill(14, { key: "reward:freythorn", category: "reminder", guide: true, body: { kind: "reward", npc: "Finn", gift: "support_gem" } }),
  "guide-trial": pill(15, { key: "trial:trial of the sekhemas", category: "reminder", guide: true, body: { kind: "trial", area: "Trial of the Sekhemas" } }),
  "guide-side": pill(16, { key: "side:mud burrow", category: "reminder", guide: true, body: { kind: "skipped_side", from: "Clearfell", side: "Mud Burrow" } }),
  "guide-waypoint": pill(17, { key: "waypoint:cemetery of the eternals", category: "reminder", guide: false, body: { kind: "waypoint", area: "Cemetery of the Eternals" } }),
  "guide-idle": pill(18, { key: "idle", category: "reminder", guide: true, body: { kind: "passives", points: 2 } }),
  "guide-map": pill(19, {
    key: "map:crypt",
    category: "map",
    guide: false,
    body: {
      kind: "map",
      area: "Crypt",
      layout: "corridors",
      boss: "Meltwax, Mockery of Faith",
      like: "Candlemass, the Living Rite",
      tip: { en: "Switches on pillars open the locked sections.", "pt-BR": "Interruptores nos pilares abrem as partes trancadas." },
    },
    highlights: highlightsOf("Crypt"),
  }),
  "guide-content": pill(20, {
    key: "content:twisted domain",
    category: "map",
    guide: false,
    body: { kind: "content", area: "Twisted Domain", mechanic: "breach" },
    highlights: highlightsOf("Twisted Domain"),
  }),
};

const zone = (area: string, done: boolean, extra: Partial<GuideState["campaign"]["zones"][number]> = {}) => ({
  area,
  town: false,
  side: false,
  waypoint: true,
  current: false,
  done,
  visited: done,
  checked: false,
  tasks: [],
  highlights: highlightsOf(area),
  ...extra,
});

export const ACTIVE_GUIDE: GuideState = {
  active: true,
  campaign: {
    act: 1,
    area: "The Grim Tangle",
    level: 7,
    class: "Ranger",
    passives_pending: 1,
    trial: null,
    open: [
      {
        key: "zone:the grim tangle",
        category: "zone",
        guide: true,
        body: { kind: "zone", area: "The Grim Tangle", act: 1, task: { kind: "boss", name: "The Rotten Druid" }, waypoint: true, next: "Cemetery of the Eternals" },
        highlights: highlightsOf("The Grim Tangle"),
      },
      { key: "idle", category: "reminder", guide: true, body: { kind: "passives", points: 1 }, highlights: [] },
    ],
    place: { area: "The Grim Tangle", kind: "zone", highlights: highlightsOf("The Grim Tangle", ["grim-tangle:waypoint"]) },
    character_known: true,
    zones: [
      zone("The Riverbank", true, { waypoint: false, checked: true, tasks: [{ task: { kind: "boss", name: "The Bloated Miller" }, done: true }] }),
      zone("Clearfell Encampment", false, { town: true }),
      zone("Clearfell", true, { tasks: [{ task: { kind: "boss", name: "Beira of the Rotten Pack" }, done: false }] }),
      zone("Mud Burrow", true, {
        side: true,
        waypoint: false,
        tasks: [
          { task: { kind: "boss", name: "The Devourer" }, done: false },
          { task: { kind: "reward", npc: "Renly", gift: null }, done: false },
        ],
      }),
      zone("The Grelwood", true, { tasks: [{ task: { kind: "boss", name: "The Brambleghast" }, done: true }] }),
      zone("The Red Vale", true, {
        tasks: [
          { task: { kind: "boss", name: "The Rust King" }, done: true },
          { task: { kind: "item", name: "Runed Spikes" }, done: true },
        ],
      }),
      zone("The Grim Tangle", false, { current: true, visited: true, tasks: [{ task: { kind: "boss", name: "The Rotten Druid" }, done: false }] }),
      zone("Cemetery of the Eternals", false, { tasks: [{ task: { kind: "boss", name: "Lachlann of Endless Lament" }, done: false }] }),
      zone("Tomb of the Consort", false, { tasks: [{ task: { kind: "boss", name: "Asinia, the Praetor's Consort" }, done: false }] }),
      zone("Mausoleum of the Praetor", false, { tasks: [{ task: { kind: "boss", name: "Draven, the Eternal Praetor" }, done: false }] }),
      zone("Hunting Grounds", false, { tasks: [{ task: { kind: "boss", name: "The Crowbell" }, done: false }] }),
      zone("Freythorn", false, {
        side: true,
        tasks: [
          { task: { kind: "boss", name: "The King in the Mists" }, done: false },
          { task: { kind: "reward", npc: "Finn", gift: "support_gem" }, done: false },
        ],
      }),
      zone("Ogham Farmlands", false),
      zone("Ogham Village", false),
      zone("The Manor Ramparts", false),
      zone("Ogham Manor", false),
    ],
  },
};
