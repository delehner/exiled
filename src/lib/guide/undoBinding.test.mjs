// Guide undos bound to the character they were for (change overlay-ia-personagem-hub, chunk C).
import { test } from "node:test";
import assert from "node:assert/strict";
import { bindToCharacter, characterKey, stillThere } from "./undoBinding.ts";

const info = (active, names = ["Lyra", "Fenrir"], league = "Dawn") => ({
  active,
  league,
  characters: names.map((name) => ({ name, class: "Ranger", level: 10 })),
});

test("the key is league + name, none in the neutral state or for a gone profile", () => {
  assert.equal(characterKey(null), null);
  assert.equal(characterKey(info(null)), null);
  assert.equal(characterKey(info("Ghost")), null);
  assert.notEqual(characterKey(info("Lyra")), characterKey(info("Lyra", ["Lyra"], "Standard")));
});

test("Desfazer runs for the same character", async () => {
  let now = info("Lyra");
  let calls = 0;
  const undo = bindToCharacter(characterKey(now), () => now, () => void calls++);
  assert.equal(await undo(), true);
  assert.equal(calls, 1);
});

test("after a switch, Desfazer is a no-op; back on the character, it runs", async () => {
  let now = info("Lyra");
  let calls = 0;
  const undo = bindToCharacter(characterKey(now), () => now, () => void calls++);
  now = info("Fenrir");
  assert.equal(await undo(), false);
  now = info(null);
  assert.equal(await undo(), false);
  now = info("Lyra");
  assert.equal(await undo(), true);
  assert.equal(calls, 1);
});

test("a gone (archived) character, or none captured, never runs", async () => {
  let now = info("Lyra");
  let calls = 0;
  const undo = bindToCharacter(characterKey(now), () => now, () => void calls++);
  now = info("Lyra", ["Fenrir"]);
  assert.equal(await undo(), false);
  assert.equal(await bindToCharacter(null, () => info("Lyra"), () => void calls++)(), false);
  assert.equal(calls, 0);
});

test("stillThere: the profile exists, active or not", () => {
  const key = characterKey(info("Lyra"));
  assert.equal(stillThere(key, info("Fenrir")), true);
  assert.equal(stillThere(key, info("Fenrir", ["Fenrir"])), false);
  assert.equal(stillThere(null, info("Lyra")), false);
});
