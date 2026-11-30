// Text -> outline -> text keeps every example game the same. Run with `npm test`, after
// `npm run wasm`.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";
import { Game, initSync, outline } from "../src/wasm/tempo_web.js";
import { writeRules, type Item } from "../src/outline.ts";

initSync({ module: readFileSync(new URL("../src/wasm/tempo_web_bg.wasm", import.meta.url)) });

const examples = new URL("../../examples/", import.meta.url);
const items = (source: string): Item[] => JSON.parse(outline(source));

for (const name of readdirSync(examples)) {
  test(`${name} survives the trip through the outline`, () => {
    const source = readFileSync(new URL(name, examples), "utf8");
    const text = writeRules(items(source)).text;
    // Same lines, comments included, so the same game.
    assert.deepEqual(items(text), items(source));
    assert.equal(new Game(text).perft(3), new Game(source).perft(3));
    // Writing it again changes nothing.
    assert.equal(writeRules(items(text)).text, text);
  });
}

test("each line knows which part of the outline wrote it", () => {
  const { text, owners } = writeRules([
    { kind: "game", name: "Tiny", id: "g" },
    { kind: "board", width: 3, height: 3, id: "b" },
    { kind: "piece", name: "king", symbol: "K", id: "p", body: [
      { kind: "step", dirs: ["all"], distance: null, mode: "", fromRank: null, id: "s" },
      { kind: "royal", id: "r" },
    ] },
  ]);
  assert.equal(text, 'game "Tiny"\nboard 3 by 3\n\npiece king K {\n  step all\n  royal\n}\n');
  assert.deepEqual(owners, ["g", "b", undefined, "p", "s", "r", "p"]);
});
