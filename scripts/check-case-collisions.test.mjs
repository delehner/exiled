// `npm test`: the guard against files that differ only by case or by a .ts/.js suffix.
import { test } from "node:test";
import assert from "node:assert/strict";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { checkRoots, findCollisions, moduleKey } from "./check-case-collisions.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");

test("moduleKey strips one .ts or .js and lowercases", () => {
  assert.equal(moduleKey("lib/foo.svelte.ts"), "lib/foo.svelte");
  assert.equal(moduleKey("lib/Foo.svelte"), "lib/foo.svelte");
  assert.equal(moduleKey("lib/Foo.JS"), "lib/foo");
  assert.equal(moduleKey("lib/foo.css"), "lib/foo.css");
});

test("files that differ only by case or .ts/.js collide", () => {
  const found = findCollisions(["lib/money.svelte.ts", "lib/Money.svelte", "lib/other.ts"]);
  assert.deepEqual(found, [{ key: "lib/money.svelte", files: ["lib/Money.svelte", "lib/money.svelte.ts"] }]);
});

test("the same name in different folders does not collide", () => {
  assert.deepEqual(findCollisions(["lib/a.ts", "app/a.ts"]), []);
});

test("distinct names do not collide, even when one is a prefix of another", () => {
  assert.deepEqual(findCollisions(["lib/craftCustom.svelte", "lib/craftCustomStore.svelte.ts", "lib/craft.ts"]), []);
});

test("a .ts and a .js with the same stem are one module name", () => {
  assert.equal(findCollisions(["lib/x.ts", "lib/x.js"]).length, 1);
});

test("the real src and design trees have no collisions", () => {
  assert.deepEqual(checkRoots(root, ["src", "design"]), []);
});
