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
