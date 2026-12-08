// Share links round-trip every game. Run with `npm test`.
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";
import { test } from "node:test";
import { packRules, shareLink, unpackRules } from "../src/share.ts";

const games = [new URL("../../examples/", import.meta.url), new URL("../src/templates/", import.meta.url)].flatMap((dir) =>
  readdirSync(dir).map((name) => ({ name, source: readFileSync(new URL(name, dir), "utf8") })),
);

test("every game comes back exactly from its link", async () => {
  for (const { name, source } of games) {
    const part = await packRules(source);
    assert.match(part, /^rules=[A-Za-z0-9_-]+$/, `${name} uses only link-safe characters`);
    assert.equal(await unpackRules(part), source, name);
    assert.equal(await unpackRules(`#${part}`), source, `${name} with the #`);
  }
});

test("links stay short", async () => {
  for (const { name, source } of games) {
    const part = await packRules(source);
    assert.ok(part.length < source.length, `${name}: ${part.length} characters for ${source.length}`);
  }
});

test("text beyond plain letters survives", async () => {
  const source = "game \"Échecs — ♞ test\"\n# ünïcødé comment ✓\n";
  assert.equal(await unpackRules(await packRules(source)), source);
});

test("a link without rules has none", async () => {
  assert.equal(await unpackRules(""), null);
  assert.equal(await unpackRules("#"), null);
  assert.equal(await unpackRules("#something-else"), null);
});

test("a link cut short is an error, not wrong rules", async () => {
  const part = await packRules(readFileSync(new URL("../../examples/chess.tempo", import.meta.url), "utf8"));
  await assert.rejects(unpackRules(part.slice(0, part.length / 2)));
  await assert.rejects(unpackRules("rules=!!!"));
});

test("the link replaces any earlier rules in the page address", async () => {
  const link = await shareLink("game \"x\"\n", "https://example.com/tempo/#rules=old");
  assert.match(link, /^https:\/\/example\.com\/tempo\/#rules=[A-Za-z0-9_-]+$/);
  assert.equal(await unpackRules(new URL(link).hash), "game \"x\"\n");
});
