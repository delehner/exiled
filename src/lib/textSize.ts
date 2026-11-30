import { DEFAULT_SETTINGS, SETTINGS_EVENT, TEXT_SIZES, type Settings } from "./types";

/** Scales the root font-size: everything sized in rem (the theme's type tokens) follows. */
export function applyTextSize(pct: number | null | undefined) {
  const size = (TEXT_SIZES as readonly number[]).includes(pct ?? NaN) ? (pct as number) : DEFAULT_SETTINGS.text_size_pct;
  document.documentElement.style.fontSize = `${size}%`;
}

/** Applies each saved change live; returns the unsubscribe function. */
export function followTextSize(): () => void {
  const onSettings = (e: Event) => applyTextSize((e as CustomEvent<Settings>).detail.text_size_pct);
  window.addEventListener(SETTINGS_EVENT, onSettings);
  return () => window.removeEventListener(SETTINGS_EVENT, onSettings);
}
