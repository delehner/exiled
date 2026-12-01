/**
 * Game icons (`src-tauri/src/game_icons.rs`): one image per URL, fetched on demand through
 * the backend's icon cache, which accepts only the CDN's HTTPS URLs. A failure resolves to
 * `null`; it is remembered for FAILURE_TTL_MS, then the icon is asked for again (offline for
 * a while, or a CDN hiccup, must not hide icons for the whole session).
 */
import { invoke } from "@tauri-apps/api/core";

/** The host the backend accepts (`icons::ALLOWED_HOSTS`); checked here too, before any call. */
const ALLOWED_HOST = "web.poecdn.com";
/** Requests in flight at once; the rest wait, so a long list never floods the backend. */
const MAX_IN_FLIGHT = 3;
/** How long a failed icon stays failed before it is requested again. */
export const FAILURE_TTL_MS = 60_000;

const results = new Map<string, Promise<string | null>>();
const failedAt = new Map<string, number>();
const waiting: (() => void)[] = [];
let inFlight = 0;

function allowed(url: string): boolean {
  try {
    const u = new URL(url);
    return u.protocol === "https:" && u.host === ALLOWED_HOST && !u.username && !u.password && !u.port;
  } catch {
    return false;
  }
}

/** Calls the backend; a synchronous throw becomes a rejection, so the slot is always freed. */
function request(url: string): Promise<string> {
  try {
    return invoke<string>("get_icon", { url });
  } catch (e) {
    return Promise.reject(e);
  }
}

/** The `data:` URL of the icon at `url`, or `null` when it is not available right now. */
export function iconSource(url: string): Promise<string | null> {
  const failed = failedAt.get(url);
  if (failed !== undefined && Date.now() - failed < FAILURE_TTL_MS) return Promise.resolve(null);
  const known = results.get(url);
  if (known) return known;
  const result = new Promise<string | null>((resolve) => {
    if (!allowed(url)) {
      resolve(null);
      return;
    }
    const run = () => {
      inFlight++;
      request(url)
        .then((src) => resolve(src))
        .catch(() => resolve(null))
        .finally(() => {
          inFlight--;
          waiting.shift()?.();
        });
    };
    if (inFlight < MAX_IN_FLIGHT) run();
    else waiting.push(run);
  }).then((src) => {
    results.delete(url);
    if (src === null) failedAt.set(url, Date.now());
    else failedAt.delete(url);
    return src;
  });
  results.set(url, result);
  return result;
}
