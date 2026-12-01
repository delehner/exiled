// Fails when two files under the given roots (default: src, design) would be the same
// module on a case-insensitive file system (Windows, macOS): `foo.svelte.ts` and `Foo.svelte`
// both map to `foo.svelte`, so `import "./foo.svelte"` picks one of them on Windows.
import { readdirSync, statSync } from "node:fs";
import { join, relative, sep, resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";

export function moduleKey(relPath) {
  return relPath.split(sep).join("/").toLowerCase().replace(/\.(ts|js)$/, "");
}

export function findCollisions(relPaths) {
  const byKey = new Map();
  for (const p of relPaths) {
    const key = moduleKey(p);
    byKey.set(key, [...(byKey.get(key) ?? []), p]);
  }
  return [...byKey.entries()]
    .filter(([, files]) => files.length > 1)
    .map(([key, files]) => ({ key, files: files.sort() }));
}

export function listFiles(root) {
  const out = [];
  const walk = (dir) => {
    for (const name of readdirSync(dir)) {
      const full = join(dir, name);
      if (statSync(full).isDirectory()) walk(full);
      else out.push(relative(root, full));
    }
  };
  walk(root);
  return out;
}

export function checkRoots(baseDir, roots) {
  const problems = [];
  for (const root of roots) {
    const dir = resolve(baseDir, root);
    for (const c of findCollisions(listFiles(dir))) {
      problems.push({ root, ...c });
    }
  }
  return problems;
}

const scriptDir = dirname(fileURLToPath(import.meta.url));

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const baseDir = resolve(scriptDir, "..");
  const roots = process.argv.length > 2 ? process.argv.slice(2) : ["src", "design"];
  const problems = checkRoots(baseDir, roots);
  if (problems.length > 0) {
    for (const p of problems) {
      console.error(`case collision in ${p.root}/ (${p.key}): ${p.files.join(", ")}`);
    }
    console.error("Rename one file of each pair so the lowercase names differ (Windows is case-insensitive).");
    process.exit(1);
  }
  console.log(`no case collisions in ${roots.join(", ")}`);
}
