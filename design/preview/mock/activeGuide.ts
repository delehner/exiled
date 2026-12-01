// The active guide's states for the preview (change `active-guide`):
// ?view=hud&hud=guide-zone|guide-town|guide-level|guide-reward|guide-trial|guide-side|guide-waypoint|guide-idle|guide-map|guide-content
// and the Guide tab's campaign step (`get_active_guide`, made-up progress in act 1).
import type { GuidePrompt, GuideState } from "../../../src/lib/activeGuide";
import type { HudView } from "../../../src/lib/types";

const pill = (id: number, prompt: GuidePrompt): HudView => ({ kind: "guide", id, prompt });

export const GUIDE_VIEWS: Record<string, HudView> = {
  "guide-zone": pill(11, {
    key: "zone:grelwood",
    category: "zone",
    guide: true,
    body: { kind: "zone", area: "The Grelwood", act: 1, task: { kind: "boss", name: "The Brambleghast" }, waypoint: true, next: "The Red Vale" },
  }),
  "guide-town": pill(12, { key: "town:grim tangle", category: "zone", guide: true, body: { kind: "town", area: "Clearfell Encampment", next: "The Grim Tangle" } }),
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
  }),
  "guide-content": pill(20, { key: "content:twisted domain", category: "map", guide: false, body: { kind: "content", area: "Twisted Domain", mechanic: "breach" } }),
};

const zone = (area: string, done: boolean, extra: Partial<GuideState["campaign"]["zones"][number]> = {}) => ({
  area,
  town: false,
  side: false,
  waypoint: true,
  current: false,
  done,
  visited: done,
  tasks: [],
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
      { key: "zone:the grim tangle", category: "zone", guide: true, body: { kind: "zone", area: "The Grim Tangle", act: 1, task: { kind: "boss", name: "The Rotten Druid" }, waypoint: true, next: "Cemetery of the Eternals" } },
      { key: "idle", category: "reminder", guide: true, body: { kind: "passives", points: 1 } },
    ],
    zones: [
      zone("The Riverbank", true, { waypoint: false, tasks: [{ task: { kind: "boss", name: "The Bloated Miller" }, done: true }] }),
      zone("Clearfell Encampment", false, { town: true }),
      zone("Clearfell", true, { tasks: [{ task: { kind: "boss", name: "Beira of the Rotten Pack" }, done: true }] }),
      zone("Mud Burrow", true, {
        side: true,
        waypoint: false,
        tasks: [
          { task: { kind: "boss", name: "The Devourer" }, done: true },
          { task: { kind: "reward", npc: "Renly", gift: null }, done: true },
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
