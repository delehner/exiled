/** Shares of a stacked bar: each part's fraction of the total, so the bar always fills. */
export interface Share {
  id: string;
  /** 0..1 of the sum of every part with a value above zero. */
  fraction: number;
}

export function shares(parts: { id: string; value: number }[]): Share[] {
  const used = parts.filter((p) => Number.isFinite(p.value) && p.value > 0);
  const total = used.reduce((sum, p) => sum + p.value, 0);
  if (total <= 0) return [];
  return used.map((p) => ({ id: p.id, fraction: p.value / total }));
}
