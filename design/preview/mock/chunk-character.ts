// Preview mocks of chunk A (Personagem (casca, faixa, Personagem)), change overlay-ia-personagem-hub. Chunk A owns this file:
// add or override commands here (and query parameters for new states) instead of editing
// fixtures.ts, so the three chunks never touch the same file. Called by ../main.ts before mount.
export function extend(commands: Record<string, unknown>, q: URLSearchParams): void {
  void commands;
  void q;
}
