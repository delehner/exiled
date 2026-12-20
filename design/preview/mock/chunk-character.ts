// Preview mocks of chunk A (Personagem (casca, faixa, Personagem)), change overlay-ia-personagem-hub. Chunk A owns this file:
// add or override commands here (and query parameters for new states) instead of editing
// fixtures.ts, so the three chunks never touch the same file. Called by ../main.ts before mount.
//
// &seen=1 (with &gear=neutral): the game log names Fenrir, a known profile ("Quem é você?" puts
// him first, "no jogo agora").
// &seen=new (with &gear=neutral): the log names a character with no profile yet.
// &ask=1 (with &gear=neutral): the login's first zone recognized nobody and the game shows
// "Which character?" (change auto-reconfirm-character); the strip says so.
export function extend(commands: Record<string, unknown>, q: URLSearchParams): void {
  // The in-game question's answers (?view=hud&hud=pick): accepted, nothing else changes here.
  commands.hud_pick_fit = null;
  commands.hud_pick_character = null;
  commands.hud_pick_other = null;
  commands.hud_pick_dismiss = null;
  const status = commands.get_log_status as { progress?: Record<string, unknown> } | undefined;
  if (q.get("ask") === "1" && status?.progress) {
    commands.get_log_status = {
      ...status,
      progress: { ...status.progress, unsure: true, ask: true, suggestion: "Fenrir" },
    };
  }
  const seen = q.get("seen");
  const getGear = commands.get_gear;
  if (seen && typeof getGear === "function") {
    commands.get_gear = (...args: unknown[]) => {
      const info = (getGear as (...a: unknown[]) => Record<string, unknown>)(...args);
      return {
        ...info,
        log_character: seen === "new" ? { name: "Ashen_Kai", class: "Monk" } : { name: "Fenrir", class: "Deadeye" },
        unsure: false,
      };
    };
  }
}

/**
 * Bounded waits (src/lib/bounded.ts), applied after every other mock so no wrapper sees a promise:
 * &upgrades=slow: the upgrades report never answers (Resumo shows "Planning the next upgrade…",
 * Melhorias "Planning the upgrades…"); &upgrades=fail: it fails; &upgrades=ctxfail: the upgrades
 * context fails (Resumo's next-upgrade card and Melhorias offer "Try again").
 */
export function extendBounded(commands: Record<string, unknown>, q: URLSearchParams): void {
  const upgrades = q.get("upgrades");
  if (upgrades === "slow") commands.suggest_upgrades = () => new Promise(() => {});
  if (upgrades === "fail") commands.suggest_upgrades = () => Promise.reject("could not plan the crafts");
  if (upgrades === "ctxfail") commands.get_upgrade_context = () => Promise.reject("could not read the build");
}
