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
