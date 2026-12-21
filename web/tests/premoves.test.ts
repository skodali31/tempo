import { test } from "node:test";
import assert from "node:assert/strict";
import { project, matches } from "../src/premoves.ts";

test("a long plan can move the same piece repeatedly without modifying the live board", () => {
  const knight = { piece: 1, side: "white" as const };
  const board = [knight, null, null];
  const queue = Array.from({ length: 1001 }, (_, i) => ({ from: i % 2, to: 1 - (i % 2) }));
  assert.deepEqual(project(board, queue), [null, knight, null]);
  assert.deepEqual(board, [knight, null, null]);
});

test("the preview allows a capture followed by a different piece moving into a vacated square", () => {
  const rook = { piece: 2, side: "black" as const };
  const pawn = { piece: 0, side: "black" as const };
  const board = [rook, pawn, { piece: 3, side: "white" as const }];
  assert.deepEqual(
    project(board, [
      { from: 0, to: 2 },
      { from: 1, to: 0 },
    ]),
    [pawn, null, rook],
  );
});

test("only legal moves match and promotion choices remain available", () => {
  const options = [1, 2].map((promotion) => ({
    from: 48,
    to: 56,
    name: "a7a8" + promotion,
    capture: false,
    promotion,
  }));
  assert.deepEqual(matches(options, { from: 48, to: 56 }), options);
  assert.deepEqual(matches(options, { from: 47, to: 56 }), []);
  assert.deepEqual(matches([], { from: 48, to: 56 }), []);
});
