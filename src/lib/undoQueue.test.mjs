// `npm test`: the undo queue (undoQueue.ts) with a fake clock.
import { test } from "node:test";
import assert from "node:assert/strict";
import { UndoQueue } from "./undoQueue.ts";

function setup() {
  let now = 0;
  const timers = new Map();
  let nextTimer = 1;
  const clock = {
    now: () => now,
    setTimeout: (fn, ms) => {
      const id = nextTimer++;
      timers.set(id, { fn, at: now + ms });
      return id;
    },
    clearTimeout: (id) => timers.delete(id),
  };
  const state = { current: null, committing: [], commits: 0 };
  const q = new UndoQueue(6000, clock, {
    current: (v) => (state.current = v),
    committing: (k) => (state.committing = k),
    committed: () => (state.commits += 1),
  });
  const advance = async (ms) => {
    now += ms;
    for (const [id, t] of [...timers]) {
      if (t.at <= now && timers.has(id)) {
        timers.delete(id);
        t.fn();
      }
    }
    await new Promise((r) => setImmediate(r));
  };
  return { q, state, advance, timers };
}

const recorder = () => {
  const ran = [];
  const make = (name, gate) => async () => {
    if (gate) await gate;
    ran.push(name);
  };
  return { ran, make };
};

test("undo drops the action: the command never runs", async () => {
  const { q, state, advance } = setup();
  const { ran, make } = recorder();
  let undone = false;
  q.defer("build", "Build removed", make("build"), { onUndo: () => (undone = true) });
  assert.equal(state.current.key, "build");
  q.cancel();
  await advance(10000);
  assert.deepEqual(ran, []);
  assert.equal(state.current, null);
  assert.ok(undone);
});

test("the command runs once when the toast expires", async () => {
  const { q, state, advance } = setup();
  const { ran, make } = recorder();
  q.defer("wealth:1", "Snapshot deleted", make("w1"));
  await advance(5999);
  assert.deepEqual(ran, []);
  await advance(1);
  await q.flush();
  assert.deepEqual(ran, ["w1"]);
  assert.equal(state.current, null);
  assert.equal(state.commits, 1);
});

test("B then C while A's commit is still running: all three commit, in order, at their time", async () => {
  const { q, state, advance } = setup();
  const { ran, make } = recorder();
  let release;
  const gate = new Promise((r) => (release = r));
  q.defer("wealth:A", "A", make("A", gate));
  q.defer("wealth:B", "B", make("B")); // commits A (blocked on the gate)
  q.defer("wealth:C", "C", make("C")); // commits B, queued after A
  assert.equal(state.current.key, "wealth:C");
  assert.deepEqual(state.committing, ["wealth:A", "wealth:B"]);
  release();
  await q.flush("nothing-matches");
  assert.deepEqual(ran, ["A", "B"]);
  // C is still pending and its own timer commits it, not earlier.
  assert.equal(state.current.key, "wealth:C");
  await advance(6000);
  await q.flush("nothing-matches");
  assert.deepEqual(ran, ["A", "B", "C"]);
  assert.equal(state.current, null);
});

test("a double click on the same item arms it once", async () => {
  const { q, advance, timers } = setup();
  const { ran, make } = recorder();
  q.defer("build", "x", make("first"));
  q.defer("build", "x", make("second"));
  assert.equal(timers.size, 1);
  await advance(6000);
  await q.flush();
  assert.deepEqual(ran, ["first"]);
});

test("hover pauses the countdown and leaving resumes it without a second timer", async () => {
  const { q, state, advance, timers } = setup();
  const { ran, make } = recorder();
  q.defer("inventory", "x", make("inv"));
  await advance(2000);
  q.pause(true);
  assert.ok(state.current.paused);
  await advance(20000);
  assert.deepEqual(ran, []);
  q.pause(false);
  q.pause(false);
  assert.equal(timers.size, 1);
  await advance(3999);
  assert.deepEqual(ran, []);
  await advance(1);
  await q.flush();
  assert.deepEqual(ran, ["inv"]);
});

test("flush with a prefix commits only a matching action", async () => {
  const { q, state } = setup();
  const { ran, make } = recorder();
  q.defer("character:Fenrir", "x", make("forget"));
  await q.flush("build");
  assert.deepEqual(ran, []);
  assert.equal(state.current.key, "character:Fenrir");
  await q.flush("character:");
  assert.deepEqual(ran, ["forget"]);
});

test("a failed commit reports the error and the queue goes on", async () => {
  const { q } = setup();
  const { ran, make } = recorder();
  let error = null;
  q.defer("build", "x", async () => {
    throw new Error("boom");
  }, { onError: (e) => (error = e) });
  q.defer("wealth:1", "y", make("w1"));
  await q.flush();
  assert.equal(error.message, "boom");
  assert.deepEqual(ran, ["w1"]);
});
