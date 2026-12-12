// Preview mocks of chunk 3 of the v2 sweep (Personagem, Guia, Ajustes leftovers, IA), change overlay-ia-personagem-hub
// (tasks section G). Chunk 3 owns this file: add or override commands here (and query
// parameters for new states) instead of editing fixtures.ts, so the sweep chunks never touch the
// same file. Called by ../main.ts before mount.

interface Step {
  guide: string[];
  guide_texts?: { code: string; params: Record<string, string>; nested?: Record<string, unknown> }[];
  suggestion: { comparison: { slot: string } };
}
interface Plan {
  steps: Step[];
}

// The upgrade plan's "Como" lines come from Rust as codes (`up_craft`, `up_buy_tier`), so the
// overlay shows them translated; the shared fixture only had the English fallback.
function withGuideTexts(report: unknown): unknown {
  const r = report as { expected?: Plan | null; conservative?: Plan | null } | null;
  if (!r) return r;
  const fix = (p: Plan | null | undefined) =>
    p && {
      ...p,
      steps: p.steps.map((st) => {
        const slot = st.suggestion.comparison.slot;
        const craft = /craft/i.test(st.guide[0] ?? "");
        const text = craft
          ? {
              code: "up_craft",
              params: { slot },
              nested: {
                base: { code: "plain", params: { text: "Dusk Shell" } },
                method: { code: "plain", params: { text: "Essence" } },
                figures: { code: "up_figures_exact", params: {} },
                mean: { code: "plain", params: { text: "64 ex" } },
                p90: { code: "plain", params: { text: "" } },
              },
            }
          : {
              code: "up_buy_tier",
              params: { slot },
              nested: {
                base: { code: "plain", params: { text: "Gauntlets" } },
                tier: { code: "up_tier_recommended", params: {} },
                what: { code: "up_what_recommended", params: {} },
              },
            };
        return { ...st, guide: [st.guide[0] ?? ""], guide_texts: [text] };
      }),
    };
  return { ...r, expected: fix(r.expected), conservative: fix(r.conservative) };
}

export function extend(commands: Record<string, unknown>, _q: URLSearchParams): void {
  const upgrades = commands.suggest_upgrades;
  if (upgrades !== undefined) {
    commands.suggest_upgrades = typeof upgrades === "function" ? (...a: unknown[]) => withGuideTexts((upgrades as (...b: unknown[]) => unknown)(...a)) : withGuideTexts(upgrades);
  }
}
