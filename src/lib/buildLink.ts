// Builds per character profile (change character-profiles): the backend keeps one build per
// profile (name, league) and shows the active profile's. The overlay never renders another
// profile's build: every build payload carries its owner, checked here before it is shown. A
// build of another character is only reachable through the explicit "copy a build" action.

/** One entry of "Copy a build from another character" (`list_builds`, on click only). */
export interface BuildSource {
  /** Opaque id for `choose_build`. */
  id: string;
  /** The character it belongs to; null for an archived build without an owner. */
  owner: string | null;
  league: string | null;
  label: string | null;
  saved_at: number;
  /** Kept from before profiles (no profile owns it). */
  archived: boolean;
}

/**
 * The build to render for the active profile: only one whose `owner` is the active profile.
 * No active profile, no owner, or another owner (e.g. a stale payload from before a switch)
 * → null, so another character's build is never shown. With `league` (the app's league,
 * `GearInfo.league`; the active profile is always of it), the build's `league` must be the
 * same too: a same-name character of an older league is another character (R-LOG-006).
 */
export function buildForActive<B extends { owner?: string | null; league?: string | null }>(
  build: B | null | undefined,
  active: string | null | undefined,
  league?: string | null,
): B | null {
  if (!build || !active || !build.owner) return null;
  if (build.owner !== active) return null;
  if (league !== undefined && (build.league ?? null) !== league) return null;
  return build;
}

/** The sources in the order shown: other characters' builds newest first, then the archived ones. */
export function sortSources(sources: BuildSource[]): BuildSource[] {
  return [...sources].sort((a, b) => Number(a.archived) - Number(b.archived) || b.saved_at - a.saved_at);
}
