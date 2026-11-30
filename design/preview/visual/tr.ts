import { i18n, formatNumber } from "../../../src/lib/i18n/index.svelte";

export const tr = <T>(d: { en: T; "pt-BR": T }): T => (i18n.locale === "pt-BR" ? d["pt-BR"] : d.en);

export const num = (n: number) => {
  const digits = n >= 100 ? 0 : n >= 1 ? 1 : 2;
  return formatNumber(n, { minimumFractionDigits: digits, maximumFractionDigits: digits });
};
