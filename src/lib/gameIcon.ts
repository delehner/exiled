/**
 * Game icons (`src-tauri/src/game_icons.rs`): one image per URL, fetched on demand through
 * the backend's icon cache, which accepts only the CDN's HTTPS URLs. A failure resolves to
 * `null` and is remembered for the session, so an icon is never requested twice.
 */
import { invoke } from "@tauri-apps/api/core";

/** The host the backend accepts (`icons::ALLOWED_HOSTS`); checked here too, before any call. */
const ALLOWED_HOST = "web.poecdn.com";
/** Requests in flight at once; the rest wait, so a long list never floods the backend. */
const MAX_IN_FLIGHT = 3;

const results = new Map<string, Promise<string | null>>();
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

/** The `data:` URL of the icon at `url`, or `null` when it is not available. */
export function iconSource(url: string): Promise<string | null> {
  const known = results.get(url);
  if (known) return known;
  const result = new Promise<string | null>((resolve) => {
    if (!allowed(url)) {
      resolve(null);
      return;
    }
    const run = () => {
      inFlight++;
      invoke<string>("get_icon", { url })
        .then((src) => resolve(src))
        .catch(() => resolve(null))
        .finally(() => {
          inFlight--;
          waiting.shift()?.();
        });
    };
    if (inFlight < MAX_IN_FLIGHT) run();
    else waiting.push(run);
  });
  results.set(url, result);
  return result;
}
