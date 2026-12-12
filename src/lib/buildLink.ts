// Builds linked to characters (change build-per-character): the backend keeps one build per
// character and shows the active character's. These helpers decide what the overlay says when
// the active character changes; the names are the player's own characters, local only.

/** A saved build the Build view offers to the active character (`list_builds`). */
export interface BuildOffer {
  id: number;
  label: string | null;
  saved_at: number;
  /** The player's characters that use it. */
  characters: string[];
  /** Linked to no character (the build saved before builds were per character). */
  unlinked: boolean;
}

export interface BuildChoices {
  character: string | null;
  offers: BuildOffer[];
}

/**
 * What the "character changed" pill does when the gear info arrives: `seen` is the active
 * character observed last (`undefined` before the first observation, which never prompts).
 * Returns the character to remember and `true` to show the pill (a new active character with
 * no build), `false` to hide it (the character has a build), `null` to leave it as it is.
 */
export function characterSwitch(
  seen: string | null | undefined,
  active: string | null,
  hasCode: boolean,
): { seen: string | null; prompt: boolean | null } {
  if (seen === undefined) return { seen: active, prompt: hasCode ? false : null };
  if (hasCode) return { seen: active, prompt: false };
  if (active !== null && active !== seen) return { seen: active, prompt: true };
  return { seen: active, prompt: null };
}

/** The offers in the order shown: the unlinked build first, then the newest. */
export function sortOffers(offers: BuildOffer[]): BuildOffer[] {
  return [...offers].sort((a, b) => Number(b.unlinked) - Number(a.unlinked) || b.saved_at - a.saved_at);
}
