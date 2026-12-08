// The line shown when the rules leave only a few moves. Run with `npm test`.
import assert from "node:assert/strict";
import { test } from "node:test";
import { forcedNote } from "../src/forced.ts";
import type { State } from "../src/tempo.ts";

const state = (forced: State["forced"], moves: number, outcome: State["outcome"] = null) =>
  ({ forced, outcome, moves: Array.from({ length: moves }, () => ({})) }) as unknown as State;

test("nothing to say when nothing limits the player", () => {
  assert.equal(forcedNote(state([], 20), "White"), null);
  assert.equal(forcedNote(state(["check"], 0, { winner: "white", text: "" }), "Black"), null);
});

test("each reason gets its own sentence", () => {
  assert.equal(
    forcedNote(state(["capture"], 3), "White"),
    "White must capture: these rules force a capture whenever one is possible, so only these 3 moves are allowed.",
  );
  assert.equal(forcedNote(state(["capture", "only"], 1), "Black"), "Black must capture, and there's only one capture to make.");
  assert.equal(forcedNote(state(["check"], 4), "Black"), "Black is in check: only the 4 moves that get out of it are allowed.");
  assert.equal(forcedNote(state(["check", "only"], 1), "You"), "You are in check, and only one move gets out of it.");
  assert.equal(forcedNote(state(["capture", "check"], 2), "The computer"), "The computer is in check and must capture: 2 moves allowed.");
  assert.equal(forcedNote(state(["only"], 1), "You"), "You have only one legal move.");
});
