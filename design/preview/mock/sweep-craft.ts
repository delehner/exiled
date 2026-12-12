// Preview mocks of chunk 1 of the v2 sweep (Craft), change overlay-ia-personagem-hub
// (tasks section G). Chunk 1 owns this file: add or override commands here (and query
// parameters for new states) instead of editing fixtures.ts, so the sweep chunks never touch the
// same file. Called by ../main.ts before mount.
//
// The real backend sends every craft text as a code (`domain::Text`) and the buy options with
// the labels of `src-tauri/src/crafting.rs`; the shared fixtures had plain English there, which
// the preview showed untranslated. Here the craft plan and the upgrade route get the same codes
// and labels the app gets.

type Json = Record<string, unknown>;
type Command = unknown;

const text = (code: string, params: Record<string, string> = {}) => ({ code, params });

/** Plan names and notes as the backend codes them (`crates/crafting/src/texts.rs`). */
const METHOD: Record<string, Json> = {
  "Best policy from the fractured base (decides at every step)": text("strategy_policy_fractured"),
  "Fractured base, Perfect Essence of Haste, desecrate": text("strategy_desecrate_fractured", { currency: "Perfect Essence of Haste", bone: "Gnawed Jawbone" }),
  "Chaos spam": text("strategy_chaos_spam"),
};
const NOTE: Record<string, Json> = {
  "Solved over every item state reachable with the available currencies.": text("note_policy_full"),
};
/** Buy labels the backend sends (the fixtures used free text). */
const BUY_LABEL: Record<string, string> = {
  "Recommended tier": "Build price: recommended",
  "Ideal tier": "Build price: ideal",
  "Budget tier": "Build price: budget",
};

function codeView(v: Json): Json {
  const view = JSON.parse(JSON.stringify(v)) as Json & {
    buy?: { label: string }[];
    plans?: { options?: { notes: string[]; note_texts?: Json[]; plan: Json & { method: string } }[] };
  };
  for (const b of view.buy ?? []) b.label = BUY_LABEL[b.label] ?? b.label;
  for (const o of view.plans?.options ?? []) {
    if (METHOD[o.plan.method]) o.plan.method_text = METHOD[o.plan.method];
    if (o.notes.length && o.notes.every((n) => NOTE[n])) o.note_texts = o.notes.map((n) => NOTE[n]);
  }
  return view;
}

const call = (c: Command, args: unknown) => (typeof c === "function" ? (c as (a: unknown) => unknown)(args) : c);

export function extend(commands: Record<string, unknown>, _q: URLSearchParams): void {
  const plan = commands.craft_plan;
  if (plan !== undefined) commands.craft_plan = (args: unknown) => codeView(call(plan, args) as Json);

  // The upgrade route's "craft it" line, coded like the rest of a route (Melhorias › Como).
  const upgrades = commands.suggest_upgrades;
  if (upgrades !== undefined) {
    commands.suggest_upgrades = (args: unknown) => {
      type Route = { steps?: { guide: string[]; guide_texts?: Json[] }[] } | null | undefined;
      const r = JSON.parse(JSON.stringify(call(upgrades, args))) as { expected?: Route; conservative?: Route };
      for (const view of [r.expected, r.conservative]) {
        for (const s of view?.steps ?? []) {
          if (s.guide.length === 1 && s.guide[0] === "Craft it (plan in Craft).") s.guide_texts = [text("craft.planInCraft")];
        }
      }
      return r;
    };
  }
}
