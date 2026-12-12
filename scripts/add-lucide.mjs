// Adds Lucide icons to src/lib/ui/lucide.ts (DESIGN.md, "Icons"), keeping the map sorted. The
// icons come from lucide-static at the version pinned in that file's license header, so the set
// stays one version; no npm dependency is added.
//
//   node scripts/add-lucide.mjs <name> [<name> ...]               fetched from unpkg.com
//   node scripts/add-lucide.mjs --from <dir> <name> [<name> ...]  from a local lucide-static/icons
//
// Names are Lucide's (https://lucide.dev/icons), e.g. `sliders-horizontal`. An icon already in the
// map is left as it is. Icons derived from Feather are covered by the MIT text already in NOTICE.
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const file = fileURLToPath(new URL("../src/lib/ui/lucide.ts", import.meta.url));
const args = process.argv.slice(2);
const fromAt = args.indexOf("--from");
const dir = fromAt >= 0 ? args.splice(fromAt, 2)[1] : null;
const names = args;
if (!names.length || names.some((n) => !/^[a-z0-9-]+$/.test(n))) {
  console.error("usage: node scripts/add-lucide.mjs [--from <lucide-static/icons dir>] <icon-name> ...");
  process.exit(2);
}

const src = readFileSync(file, "utf8").replace(/\r\n/g, "\n");
const version = src.match(/lucide-static (\d+\.\d+\.\d+)/)?.[1];
if (!version) throw new Error("lucide.ts: no 'lucide-static <version>' in the license header");
const head = "export const LUCIDE = {\n";
const start = src.indexOf(head) + head.length;
const end = src.indexOf("} as const;", start);
const lines = src.slice(start, end).split("\n").filter(Boolean);
const key = (l) => l.trim().match(/^"?([a-z0-9-]+)"?:/)[1];
const map = new Map(lines.map((l) => [key(l), l]));

async function svgOf(name) {
  if (dir) return readFileSync(join(dir, `${name}.svg`), "utf8");
  const url = `https://unpkg.com/lucide-static@${version}/icons/${name}.svg`;
  const res = await fetch(url);
  if (!res.ok) throw new Error(`${url}: HTTP ${res.status} (is "${name}" a Lucide icon of ${version}?)`);
  return res.text();
}

let added = 0;
for (const n of names) {
  if (map.has(n)) continue;
  const svg = await svgOf(n);
  const inner = svg
    .slice(svg.indexOf(">", svg.indexOf("<svg")) + 1, svg.lastIndexOf("</svg>"))
    .split("\n")
    .map((s) => s.trim())
    .filter(Boolean)
    .join("");
  const k = /^[a-z][a-z0-9]*$/.test(n) ? n : JSON.stringify(n);
  map.set(n, `  ${k}: ${JSON.stringify(inner)},`);
  added++;
}
const sorted = [...map.keys()].sort().map((k) => map.get(k));
writeFileSync(file, src.slice(0, start) + sorted.join("\n") + "\n" + src.slice(end));
console.log(`lucide.ts: ${added} added, ${map.size} icons (lucide-static ${version})`);
