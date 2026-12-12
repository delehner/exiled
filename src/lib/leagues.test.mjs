// The blank League setting never falls back to a hardcore league silently: Settings says so
// (change `poe2-1-0-compat`).
import { test } from "node:test";
import assert from "node:assert/strict";
import { isHardcoreLeague } from "./leagues.ts";

test("hardcore leagues are told apart like the Rust side", () => {
  for (const name of ["Hardcore", "HC Conquerors of Wraeclast", " hc New "]) assert.ok(isHardcoreLeague(name), name);
  for (const name of ["Standard", "Conquerors of Wraeclast", "Hcx", "Arch HC"]) assert.ok(!isHardcoreLeague(name), name);
});
