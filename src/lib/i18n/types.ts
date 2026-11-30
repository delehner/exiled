/** A message: plain text with `{name}` placeholders, or plural forms picked by `count`. */
export type Plural = {
  zero?: string;
  one?: string;
  two?: string;
  few?: string;
  many?: string;
  other: string;
};
export type Message = string | Plural;

/** Overlay languages, as BCP 47 tags (the same list as `UI_LANGUAGES` in src-tauri/src/settings.rs). */
export const LOCALES = ["en", "pt-BR", "es", "ru", "zh-CN", "ja", "ko"] as const;
export type Locale = (typeof LOCALES)[number];

/** Each language's name in that language, for the picker. */
export const LOCALE_NAMES: Record<Locale, string> = {
  en: "English",
  "pt-BR": "Português (Brasil)",
  es: "Español",
  ru: "Русский",
  "zh-CN": "简体中文",
  ja: "日本語",
  ko: "한국어",
};
