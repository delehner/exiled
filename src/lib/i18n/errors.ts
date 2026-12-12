// Pricing errors arrive as English text plus a code (`pricing::ErrorCode`); shown in the
// overlay's language when the catalog has `error.<code>`, else as they came.
import { t, type MessageKey } from "./index.svelte";
import { en } from "./locales/en";

export interface ErrorCode {
  code: string;
  params: Record<string, string>;
}

export function reasonText(message: string, code?: ErrorCode | null): string {
  if (!code) return message === "No price data for this item yet" ? t("error.no_price_data") : message;
  const key = `error.${code.code}`;
  return key in en ? t(key as MessageKey, code.params) : message;
}

/** An error a command returned as `{ message, code }` (e.g. Wealth's `WealthError`). */
export interface CodedError {
  message: string;
  code: ErrorCode | null;
}

function isCoded(e: unknown): e is CodedError {
  return typeof e === "object" && e !== null && typeof (e as CodedError).message === "string";
}

/** The code of a command error, when it has one. */
export function errorCode(e: unknown): string | null {
  return isCoded(e) ? (e.code?.code ?? null) : null;
}

/** A command error in the overlay's language: by its code when the catalog has
 * `error.<code>`, else its English text. */
export function commandErrorText(e: unknown): string {
  if (isCoded(e)) return reasonText(e.message, e.code);
  return typeof e === "string" ? e : String(e);
}
