// In-house i18n: typed catalogs per locale (./locales), `t()` with `{name}` placeholders and
// plurals by Intl.PluralRules, and Intl number/date formatting. English is the source and
// the fallback; every other catalog must have every key (checked by the compiler through
// `Catalog`, and by `npm test`).
import { en, type MessageKey } from "./locales/en";
import { ptBR } from "./locales/pt-BR";
import { es } from "./locales/es";
import { ru } from "./locales/ru";
import { zhCN } from "./locales/zh-CN";
import { ja } from "./locales/ja";
import { ko } from "./locales/ko";
import { LOCALES, type Locale, type Message } from "./types";

export { LOCALES, LOCALE_NAMES, type Locale } from "./types";
export type { MessageKey } from "./locales/en";

const CATALOGS: Record<Locale, Record<MessageKey, Message>> = {
  en,
  "pt-BR": ptBR,
  es,
  ru,
  "zh-CN": zhCN,
  ja,
  ko,
};

type Params = Record<string, string | number>;

let current = $state<Locale>("en");
/** Pseudo-localized English (longer, accented), to find clipped text: `?locale=pseudo` in the design preview. */
let pseudo = $state(false);

export const i18n = {
  get locale(): Locale {
    return current;
  },
};

export function isLocale(value: unknown): value is Locale {
  return typeof value === "string" && (LOCALES as readonly string[]).includes(value);
}

/** The best overlay language for the system's languages (`navigator.languages`), else English. */
export function detectLocale(preferred: readonly string[] = navigator.languages ?? [navigator.language]): Locale {
  for (const tag of preferred) {
    if (isLocale(tag)) return tag;
    const [lang] = tag.toLowerCase().split("-");
    if (lang === "pt") return "pt-BR";
    if (lang === "zh") return "zh-CN";
    const match = LOCALES.find((l) => l.toLowerCase() === lang);
    if (match) return match;
  }
  return "en";
}

/** Sets the overlay language: the saved one, or the system's when `null`. */
export function setLocale(locale: string | null | undefined, options: { pseudo?: boolean } = {}) {
  current = isLocale(locale) ? locale : detectLocale();
  pseudo = options.pseudo ?? pseudo;
  if (typeof document !== "undefined") document.documentElement.lang = current;
}

/** The message for `key` in the current language, with `{name}` placeholders filled. */
export function t(key: MessageKey, params?: Params): string {
  const message = CATALOGS[current][key] ?? en[key];
  const text = render(message, current, params);
  return pseudo ? pseudoize(text) : text;
}

export function render(message: Message, locale: Locale, params?: Params): string {
  let text: string;
  if (typeof message === "string") {
    text = message;
  } else {
    const count = Number(params?.count ?? 0);
    const exact = count === 0 ? message.zero : undefined;
    const form = new Intl.PluralRules(locale).select(count) as keyof typeof message;
    text = exact ?? message[form] ?? message.other;
  }
  if (!params) return text;
  return text.replace(/\{(\w+)\}/g, (whole, name: string) => {
    const value = params[name];
    if (value === undefined) return whole;
    return typeof value === "number" ? formatNumber(value, { maximumFractionDigits: 2 }, locale) : value;
  });
}

const numberFormats = new Map<string, Intl.NumberFormat>();

export function formatNumber(value: number, options: Intl.NumberFormatOptions = {}, locale: Locale = current): string {
  const key = `${locale}|${JSON.stringify(options)}`;
  let f = numberFormats.get(key);
  if (!f) {
    f = new Intl.NumberFormat(locale, options);
    numberFormats.set(key, f);
  }
  return f.format(value);
}

export function formatDate(value: Date | number | string, options: Intl.DateTimeFormatOptions = { dateStyle: "medium" }): string {
  const date = value instanceof Date ? value : new Date(value);
  return new Intl.DateTimeFormat(current, options).format(date);
}

/** "[Ŝéţţîñĝš ~~~]": accented and about 40% longer, placeholders kept. */
export function pseudoize(text: string): string {
  const map: Record<string, string> = {
    a: "á", e: "é", i: "î", o: "ö", u: "ü", c: "ç", n: "ñ", s: "š", y: "ý", A: "Å", E: "É", I: "Î", O: "Ö", U: "Ü", S: "Š", C: "Ç", N: "Ñ",
  };
  const body = text.replace(/\{\w+\}|./gs, (ch) => (ch.length > 1 ? ch : (map[ch] ?? ch)));
  const pad = "~".repeat(Math.ceil(text.length * 0.4));
  return `[${body}${pad ? ` ${pad}` : ""}]`;
}
