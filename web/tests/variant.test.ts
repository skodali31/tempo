// The visual builder's editing, checked against real games. Run with `npm test`.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";
import { Game, initSync, outline } from "../src/wasm/tempo_web.js";
import { writeRules, type Item, type Statement } from "../src/outline.ts";
import {
  atomsOf,
  deletePiece,
  newPiece,
  pieceList,
  readSetup,
  reletterPiece,
  renamePiece,
  resizeBoard,
  setupOf,
  statementsOf,
  toggle,
  withMoves,
  writeSetup,
  type Atom,
} from "../src/variant.ts";

initSync({ module: readFileSync(new URL("../src/wasm/tempo_web_bg.wasm", import.meta.url)) });

const games = [new URL("../../examples/", import.meta.url), new URL("../src/templates/", import.meta.url)].flatMap((dir) =>
  readdirSync(dir).map((name) => ({ name, source: readFileSync(new URL(name, dir), "utf8") })),
);
const items = (source: string): Item[] => JSON.parse(outline(source));
const text = (xs: Item[]) => writeRules(xs).text;
const moves = (body: Statement[]) => body.filter((s) => s.kind === "step" || s.kind === "slide" || s.kind === "leap");

for (const { name, source } of games) {
  test(`${name}: every piece and the setup come back unchanged from the builder`, () => {
    for (const piece of pieceList(items(source))) {
      assert.deepEqual(statementsOf(atomsOf(piece.body)), moves(piece.body), piece.name);
      assert.deepEqual(withMoves(piece.body, atomsOf(piece.body)), piece.body, piece.name);
    }
    const xs = items(source);
    const setup = xs.find((x) => x.kind === "setup");
    const board = xs.find((x) => x.kind === "board");
    assert(setup?.kind === "setup" && board?.kind === "board");
    assert.equal(writeSetup(readSetup(setup.text, board.width, board.height), board.width, board.height), setup.text);
  });

  test(`${name} compiles`, () => {
    assert(new Game(source).perft(2) > 0);
  });
}

const click = (atoms: Atom[], squares: [number, number][], tool: "jump" | "slide" = "jump") =>
  squares.reduce((a, [dx, dy]) => toggle(a, dx, dy, tool, ""), atoms);
// Moves are mirrored left and right, so one side is enough.
const around: [number, number][] = [[0, 1], [1, 1], [1, 0], [1, -1], [0, -1]];

test("clicking the squares around a piece makes a king", () => {
  assert.deepEqual(statementsOf(click([], around)), [
    { kind: "step", dirs: ["all"], distance: null, mode: "", fromRank: null },
  ]);
});

test("sliding to the edges makes a rook, and a jump makes a knight", () => {
  const rook = click([], [[0, 4], [0, -4], [4, 0]], "slide");
  assert.deepEqual(statementsOf(rook), [{ kind: "slide", dirs: ["orthogonal"], limit: null, mode: "", fromRank: null }]);
  const knight = click([], [[1, 2]]);
  assert.deepEqual(statementsOf(knight), [{ kind: "leap", dx: 1, dy: 2, mode: "", fromRank: null }]);
  // Any of the knight's eight squares turns the jump off again.
  assert.deepEqual(click(knight, [[-2, -1]]), []);
});

test("clicking inside a slide cuts it short, and its tip removes it", () => {
  const rook = click([], [[0, 4]], "slide");
  const short = click(rook, [[0, 2]], "slide");
  assert.deepEqual(statementsOf(short), [{ kind: "slide", dirs: ["forward"], limit: 2, mode: "", fromRank: null }]);
  assert.deepEqual(click(short, [[0, 2]], "slide"), []);
});

test("only-capturing moves keep their own line", () => {
  const atoms = toggle(toggle([], 0, 1, "jump", "quiet"), 1, 1, "jump", "capture");
  assert.equal(
    text([{ kind: "piece", name: "pawn", symbol: "P", body: statementsOf(atoms) }]),
    "piece pawn P {\n  step forward quiet\n  step forward-diagonal capture\n}\n",
  );
});

const chess = readFileSync(new URL("../../examples/chess.tempo", import.meta.url), "utf8");

test("renaming, relettering, and deleting pieces keep the game playable", () => {
  let xs = renamePiece(items(chess), "queen", "vizier");
  assert.match(text(xs), /promote on rank 8 to vizier rook bishop knight/);
  xs = reletterPiece(xs, "Q", "V");
  assert.match(text(xs), /setup "rnbvkbnr\/pppppppp\/8\/8\/8\/8\/PPPPPPPP\/RNBVKBNR"/);
  xs = deletePiece(xs, "knight");
  assert.match(text(xs), /setup "r1bvkb1r\/pppppppp\/8\/8\/8\/8\/PPPPPPPP\/R1BVKB1R"/);
  assert.match(text(xs), /promote on rank 8 to vizier rook bishop\n/);
  xs = [...xs, newPiece(xs)];
  assert(new Game(text(xs)).perft(2) > 0);
});

test("resizing the board keeps both armies on it", () => {
  const small = resizeBoard(items(chess), 8, 6);
  assert.match(text(small), /board 8 by 6/);
  assert.equal(setupOf(small).filter(Boolean).length, 32);
  // Castling still fits on an 8-wide board; squares off a narrower one drop it.
  assert.match(text(small), /castle kingside/);
  assert.doesNotMatch(text(resizeBoard(items(chess), 6, 8)), /castle kingside/);
  assert.doesNotMatch(text(resizeBoard(items(chess), 4, 8)), /^castle/m);
});
