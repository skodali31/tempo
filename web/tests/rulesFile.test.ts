import assert from "node:assert/strict";
import { test } from "node:test";
import { namedRules, parseLibrary, variantName } from "../src/rulesFile.ts";

const source = '# game "Old"\n  game  "Test" # Test\nboard 6 by 6\n';

test("naming changes only the declaration, including for literal replacement characters", () => {
  assert.equal(variantName(source), "Test");
  const name = "Café $& $1";
  const renamed = namedRules(source, name);
  assert.equal(renamed, '# game "Old"\n  game  "Café $& $1" # Test\nboard 6 by 6\n');
  assert.equal(variantName(renamed), name);
});

test("invalid names and missing declarations fail without rewriting the rules", () => {
  for (const name of ["", 'a"b', "a\\b", "a\nb"]) assert.throws(() => namedRules(source, name));
  assert.throws(() => namedRules("# game \"Old\"", "New"));
});

test("a missing library is empty, but corrupt entries must never silently become an empty library", () => {
  assert.deepEqual(parseLibrary(null), []);
  const entries = [{ name: "Test", source }];
  assert.deepEqual(parseLibrary(JSON.stringify(entries)), entries);
  for (const bad of ["{", "null", "[{}]", "[null]"]) assert.throws(() => parseLibrary(bad));
});
