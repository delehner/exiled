// What stops a craft target from being planned, as the Craft view shows it: the message of each
// issue (`domain::CraftIssue`), the rows to mark and the rows to leave out.
import type { CraftIssue } from "./domain";
import type { MessageKey } from "./i18n/locales/en";

/** The catalog key and values of an issue's sentence. */
export function issueMessage(i: CraftIssue): { key: MessageKey; values: Record<string, string | number> } {
  switch (i.code) {
    case "too_many_affixes":
      return {
        key: i.side === "prefix" ? "craft.issue.prefixes" : i.side === "suffix" ? "craft.issue.suffixes" : "craft.issue.affixes",
        values: { have: i.have, max: i.max },
      };
    case "same_group":
      return { key: "craft.issue.sameGroup", values: { a: i.a, b: i.b } };
    case "not_in_pool":
      return { key: "craft.issue.notInPool", values: { template: i.template, base: i.base } };
    case "level_too_low":
      return { key: "craft.issue.levelTooLow", values: { template: i.template, level: i.level, needs: i.needs } };
    case "tier_unreachable":
      return { key: "craft.issue.tierUnreachable", values: { template: i.template, best: i.best } };
    case "no_desecration":
      return { key: "craft.issue.noDesecration", values: { template: i.template } };
    case "group_too_few":
      return { key: "craft.issue.groupTooFew", values: { count: i.count, available: i.available } };
    case "group_count":
      return { key: "craft.issue.groupCount", values: { count: i.count, max: i.max } };
    case "too_many_groups":
      return { key: "craft.issue.tooManyGroups", values: { have: i.have, max: i.max } };
    case "groups_shortage":
      return { key: "craft.issue.groupsShortage", values: { slots: i.slots, mods: i.mods } };
  }
}

/** The sent groups (indices) any issue is about, once each. */
export function issueGroups(issues: CraftIssue[]): number[] {
  return [...new Set(issues.flatMap((i) => i.groups ?? []))].sort((a, b) => a - b);
}

/** The sent groups to leave out to plan what is possible, once each. */
export function dropGroups(issues: CraftIssue[]): number[] {
  return [...new Set(issues.flatMap((i) => i.drop_groups ?? []))].sort((a, b) => a - b);
}

/** What a sent group's count can be lowered to (the most mods its members can give), when an issue says so. */
export function reduceTo(issues: CraftIssue[], group: number): number | null {
  for (const i of issues) {
    if (i.code === "group_too_few" && (i.groups ?? []).includes(group) && i.available >= 1) return i.available;
  }
  return null;
}

/** The sent stats (indices) any issue is about, once each. */
export function issueStats(issues: CraftIssue[]): number[] {
  return [...new Set(issues.flatMap((i) => i.stats))].sort((a, b) => a - b);
}

/** The sent stats to leave out to plan what is possible, once each. */
export function dropStats(issues: CraftIssue[]): number[] {
  return [...new Set(issues.flatMap((i) => i.drop))].sort((a, b) => a - b);
}

/** Rows of the view (stat lines grouped by hybrid) from the target's stats: the indices of
 * each row's lines, in order. Lines with the same `hybrid` number are one row. */
export function rowsOf(stats: { hybrid?: number | null }[]): number[][] {
  const rows: number[][] = [];
  const byHybrid = new Map<number, number[]>();
  stats.forEach((s, i) => {
    const h = s.hybrid;
    if (h === null || h === undefined) {
      rows.push([i]);
      return;
    }
    const row = byHybrid.get(h);
    if (row) row.push(i);
    else {
      const fresh = [i];
      byHybrid.set(h, fresh);
      rows.push(fresh);
    }
  });
  return rows;
}
