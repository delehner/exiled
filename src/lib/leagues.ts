/** A hardcore league ("Hardcore", "HC <league>"), as `pricing::leagues::is_hardcore` says. */
export function isHardcoreLeague(name: string): boolean {
  const n = name.trim().toLowerCase();
  return n === "hardcore" || n.startsWith("hc ");
}
