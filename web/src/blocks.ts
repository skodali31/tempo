// The block editor's blocks: one block per kind of line in a rules file, and the
// conversions between a Blockly workspace and an outline (see outline.ts).
import * as Blockly from "blockly/core";
import * as En from "blockly/msg/en";
import { DIRECTIONS, type Item, type Mode, type Statement } from "./outline";

Blockly.setLocale(En as unknown as { [key: string]: string });

// Lines at the top of the file connect to each other; moves connect inside a piece.
// Comments can go in either place.
const ITEM = "item";
const STMT = "stmt";

const HUES = { game: 210, piece: 20, move: 35, rule: 290, end: 140, note: 60 };

// Validators: each cleans what was typed, or returns null to refuse it.
const VALID: Record<string, (v: string) => string | null> = {
  word: (v) => (/^[a-z][a-z0-9_-]*$/i.test(v.trim()) ? v.trim() : null),
  symbol: (v) => (/^[a-z]$/i.test(v.trim()) ? v.trim() : null),
  text: (v) => v.replace(/["\n]/g, ""),
  comment: (v) => v.replace(/\n/g, " "),
  number: (v) => (/^\d{1,2}$/.test(v.trim()) ? v.trim() : null),
  maybeNumber: (v) => (/^\d{0,2}$/.test(v.trim()) ? v.trim() : null),
  dirs: (v) => list(v, (w) => DIRECTIONS.includes(w), false),
  words: (v) => list(v, (w) => /^[a-z][a-z0-9_-]*$/i.test(w), false),
  maybeWords: (v) => list(v, (w) => /^[a-z][a-z0-9_-]*$/i.test(w), true),
  squares: (v) => list(v, (w) => /^[a-p]([1-9]|1[0-6])$/.test(w), false),
  square: (v) => (/^[a-p]([1-9]|1[0-6])$/.test(v.trim().toLowerCase()) ? v.trim().toLowerCase() : null),
};

function list(v: string, ok: (w: string) => boolean, empty: boolean): string | null {
  const words = v.trim().toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return empty ? "" : null;
  return words.every(ok) ? words.join(" ") : null;
}

/** A text field that only takes what `VALID[check]` accepts. */
const field = (name: string, check: keyof typeof VALID, text = "") => ({
  type: "field_input",
  name,
  text,
  check,
});

const MODE = {
  type: "field_dropdown",
  name: "MODE",
  options: [
    ["onto any square", "any"],
    ["quiet: onto empty squares", "quiet"],
    ["capture: only capturing", "capture"],
  ],
};

type Arg = { type: string; name?: string; check?: string; [key: string]: unknown };
type Def = { type: string; message0: string; args0: Arg[]; tooltip: string; hue: number; slot: string | string[]; body?: boolean };

const DEFS: Def[] = [
  { type: "game", message0: "game %1", args0: [field("NAME", "text", "My game")], tooltip: "The game's name", hue: HUES.game, slot: ITEM },
  { type: "board", message0: "board %1 by %2", args0: [field("WIDTH", "number", "8"), field("HEIGHT", "number", "8")], tooltip: "Width, then height. Up to 16 by 16", hue: HUES.game, slot: ITEM },
  { type: "setup", message0: "setup %1", args0: [field("TEXT", "text", "8/8/8/8/8/8/8/8")], tooltip: "The starting position, top row first. Capital letters are White, small letters are Black, numbers count empty squares", hue: HUES.game, slot: ITEM },
  { type: "piece", message0: "piece %1 letter %2", args0: [field("NAME", "word", "knight"), field("SYMBOL", "symbol", "N")], tooltip: "A piece: its name, the letter used for it in setup, and its moves inside", hue: HUES.piece, slot: ITEM, body: true },
  { type: "step", message0: "step %1 distance %2 %3 from rank %4", args0: [field("DIRS", "dirs", "all"), field("DISTANCE", "maybeNumber"), MODE, field("FROM", "maybeNumber")], tooltip: "Move one square in these directions, or exactly this many in a straight line. Directions: " + DIRECTIONS.join(", "), hue: HUES.move, slot: STMT },
  { type: "slide", message0: "slide %1 up to %2 %3 from rank %4", args0: [field("DIRS", "dirs", "diagonal"), field("LIMIT", "maybeNumber"), MODE, field("FROM", "maybeNumber")], tooltip: "Move any distance until blocked, or at most this many squares. Directions: " + DIRECTIONS.join(", "), hue: HUES.move, slot: STMT },
  { type: "leap", message0: "leap ( %1 , %2 ) %3 from rank %4", args0: [field("DX", "number", "1"), field("DY", "number", "2"), MODE, field("FROM", "maybeNumber")], tooltip: "Jump this far one way and the other, in every direction, over anything in between", hue: HUES.move, slot: STMT },
  { type: "royal", message0: "royal", args0: [], tooltip: "This piece can be checked and checkmated, like a king", hue: HUES.move, slot: STMT },
  { type: "promote", message0: "promote on rank %1 to %2", args0: [field("RANK", "number", "8"), field("TO", "words", "queen")], tooltip: "Reaching that rank turns it into one of these pieces", hue: HUES.move, slot: STMT },
  { type: "castle", message0: "castle %1 king %2 → %3 rook %4 → %5", args0: [field("NAME", "word", "kingside"), field("KING_FROM", "square", "e1"), field("KING_TO", "square", "g1"), field("ROOK_FROM", "square", "h1"), field("ROOK_TO", "square", "f1")], tooltip: "A castling move: where the king and rook start and land, from White's side", hue: HUES.rule, slot: ITEM },
  { type: "rule", message0: "rule %1", args0: [{ type: "field_dropdown", name: "RULE", options: [["en-passant", "en-passant"], ["forced-captures", "forced-captures"]] }], tooltip: "en-passant: pawns that step two squares can be captured in passing. forced-captures: if you can capture, you must", hue: HUES.rule, slot: ITEM },
  { type: "explosions", message0: "rule explosions radius %1 spare %2", args0: [field("RADIUS", "maybeNumber", "1"), field("SPARE", "maybeWords", "pawn")], tooltip: "Captures explode, removing pieces this close except the spared kinds", hue: HUES.rule, slot: ITEM },
  { type: "win", message0: "win by %1", args0: [{ type: "field_dropdown", name: "BY", options: [["checkmate", "checkmate"], ["no-moves", "no-moves"]] }], tooltip: "checkmate: checkmate the royal piece. no-moves: win when you have no legal moves left", hue: HUES.end, slot: ITEM },
  { type: "winCapturing", message0: "win by capturing %1", args0: [field("PIECE", "word", "king")], tooltip: "Win by taking every piece of this kind", hue: HUES.end, slot: ITEM },
  { type: "winReaching", message0: "win by reaching %1 with %2", args0: [field("SQUARES", "squares", "d4 e4 d5 e5"), field("PIECE", "word", "king")], tooltip: "Win by getting that piece to one of these squares (from White's side)", hue: HUES.end, slot: ITEM },
  { type: "draw", message0: "draw by stalemate", args0: [], tooltip: "No legal moves while not in check is a draw", hue: HUES.end, slot: ITEM },
  { type: "comment", message0: "# %1", args0: [field("TEXT", "comment", "a note")], tooltip: "A note for people reading the rules; the game ignores it", hue: HUES.note, slot: [ITEM, STMT] },
];

const PREFIX = "tempo_";

// Which validator each text field uses, by block type and field name.
const CHECKS = new Map(
  DEFS.map((d) => [
    PREFIX + d.type,
    new Map(d.args0.flatMap((a): [string, string][] => (a.name && a.check ? [[a.name, a.check]] : []))),
  ]),
);

// Registering twice is an error, which the dev server's hot reload would cause.
if (!Blockly.Extensions.isRegistered("tempo_validators")) {
  Blockly.Extensions.register("tempo_validators", function (this: Blockly.Block) {
    for (const [name, check] of CHECKS.get(this.type) ?? []) {
      this.getField(name)?.setValidator((v: string) => VALID[check](v));
    }
  });
}

Blockly.common.defineBlocksWithJsonArray(
  DEFS.map((d) => ({
    type: PREFIX + d.type,
    message0: d.message0 + (d.body ? " %" + (d.args0.length + 1) : ""),
    args0: [
      ...d.args0.map((a) => ({ ...a, check: undefined })),
      ...(d.body ? [{ type: "input_statement", name: "BODY", check: STMT }] : []),
    ],
    previousStatement: d.slot,
    nextStatement: d.slot,
    colour: d.hue,
    tooltip: d.tooltip,
    inputsInline: true,
    extensions: ["tempo_validators"],
  })),
);

/** The toolbox: every block, grouped, with sensible starting values. */
export const TOOLBOX = {
  kind: "categoryToolbox",
  contents: [
    { name: "Game", types: ["game", "board", "setup"], hue: HUES.game },
    { name: "Pieces", types: ["piece", "step", "slide", "leap", "royal", "promote"], hue: HUES.piece },
    { name: "Rules", types: ["castle", "rule", "explosions"], hue: HUES.rule },
    { name: "Winning", types: ["win", "winCapturing", "winReaching", "draw"], hue: HUES.end },
    { name: "Notes", types: ["comment"], hue: HUES.note },
  ].map((c) => ({
    kind: "category",
    name: c.name,
    colour: String(c.hue),
    contents: c.types.map((t) => ({ kind: "block", type: PREFIX + t })),
  })),
};

// Outline -> blocks.

type State = { type: string; id?: string; fields?: Record<string, string>; inputs?: Record<string, { block: State }>; next?: { block: State } };

const num = (n: number | null) => (n === null ? "" : String(n));
const moveFields = (mode: Mode, fromRank: number | null) => ({ MODE: mode || "any", FROM: num(fromRank) });

function statementState(s: Statement): State {
  const type = PREFIX + s.kind;
  switch (s.kind) {
    case "comment":
      return { type, fields: { TEXT: s.text } };
    case "step":
      return { type, fields: { DIRS: s.dirs.join(" "), DISTANCE: num(s.distance), ...moveFields(s.mode, s.fromRank) } };
    case "slide":
      return { type, fields: { DIRS: s.dirs.join(" "), LIMIT: num(s.limit), ...moveFields(s.mode, s.fromRank) } };
    case "leap":
      return { type, fields: { DX: String(s.dx), DY: String(s.dy), ...moveFields(s.mode, s.fromRank) } };
    case "royal":
      return { type };
    case "promote":
      return { type, fields: { RANK: String(s.rank), TO: s.to.join(" ") } };
  }
}

function itemState(item: Item): State {
  const type = PREFIX + item.kind;
  switch (item.kind) {
    case "comment":
      return { type, fields: { TEXT: item.text } };
    case "game":
      return { type, fields: { NAME: item.name } };
    case "board":
      return { type, fields: { WIDTH: String(item.width), HEIGHT: String(item.height) } };
    case "setup":
      return { type, fields: { TEXT: item.text } };
    case "piece": {
      const body = chain(item.body.map(statementState));
      return { type, fields: { NAME: item.name, SYMBOL: item.symbol }, ...(body && { inputs: { BODY: { block: body } } }) };
    }
    case "castle":
      return { type, fields: { NAME: item.name, KING_FROM: item.kingFrom, KING_TO: item.kingTo, ROOK_FROM: item.rookFrom, ROOK_TO: item.rookTo } };
    case "rule":
      return { type, fields: { RULE: item.rule } };
    case "explosions":
      return { type, fields: { RADIUS: num(item.radius), SPARE: item.spare.join(" ") } };
    case "win":
      return { type, fields: { BY: item.by } };
    case "winCapturing":
      return { type, fields: { PIECE: item.piece } };
    case "winReaching":
      return { type, fields: { SQUARES: item.squares.join(" "), PIECE: item.piece } };
    case "draw":
      return { type };
  }
}

function chain(states: State[]): State | undefined {
  return states.reduceRight<State | undefined>((next, s) => (next ? { ...s, next: { block: next } } : s), undefined);
}

/** Replaces the workspace's blocks with an outline, as one stack of blocks. */
export function loadOutline(ws: Blockly.WorkspaceSvg, items: Item[]) {
  const top = chain(items.map(itemState));
  Blockly.serialization.workspaces.load(
    { blocks: { languageVersion: 0, blocks: top ? [{ ...top, x: 16, y: 16 }] : [] } },
    ws,
  );
}

// Blocks -> outline.

const words = (v: string) => v.split(" ").filter(Boolean);
const maybe = (v: string) => (v === "" ? null : Number(v));

function readStatement(b: Blockly.Block): Statement | null {
  const f = (name: string) => String(b.getFieldValue(name) ?? "");
  const mode = () => (f("MODE") === "any" ? "" : f("MODE")) as Mode;
  const id = b.id;
  switch (b.type.slice(PREFIX.length)) {
    case "comment":
      return { id, kind: "comment", text: f("TEXT") };
    case "step":
      return { id, kind: "step", dirs: words(f("DIRS")), distance: maybe(f("DISTANCE")), mode: mode(), fromRank: maybe(f("FROM")) };
    case "slide":
      return { id, kind: "slide", dirs: words(f("DIRS")), limit: maybe(f("LIMIT")), mode: mode(), fromRank: maybe(f("FROM")) };
    case "leap":
      return { id, kind: "leap", dx: Number(f("DX")), dy: Number(f("DY")), mode: mode(), fromRank: maybe(f("FROM")) };
    case "royal":
      return { id, kind: "royal" };
    case "promote":
      return { id, kind: "promote", rank: Number(f("RANK")), to: words(f("TO")) };
  }
  return null;
}

function readItem(b: Blockly.Block): Item | null {
  const f = (name: string) => String(b.getFieldValue(name) ?? "");
  const id = b.id;
  switch (b.type.slice(PREFIX.length)) {
    case "comment":
      return { id, kind: "comment", text: f("TEXT") };
    case "game":
      return { id, kind: "game", name: f("NAME") };
    case "board":
      return { id, kind: "board", width: Number(f("WIDTH")), height: Number(f("HEIGHT")) };
    case "setup":
      return { id, kind: "setup", text: f("TEXT") };
    case "piece": {
      const body: Statement[] = [];
      for (let s = b.getInputTargetBlock("BODY"); s; s = s.getNextBlock()) {
        const stmt = readStatement(s);
        if (stmt) body.push(stmt);
      }
      return { id, kind: "piece", name: f("NAME"), symbol: f("SYMBOL"), body };
    }
    case "castle":
      return { id, kind: "castle", name: f("NAME"), kingFrom: f("KING_FROM"), kingTo: f("KING_TO"), rookFrom: f("ROOK_FROM"), rookTo: f("ROOK_TO") };
    case "rule":
      return { id, kind: "rule", rule: f("RULE") as "en-passant" | "forced-captures" };
    case "explosions":
      return { id, kind: "explosions", radius: maybe(f("RADIUS")), spare: words(f("SPARE")) };
    case "win":
      return { id, kind: "win", by: f("BY") as "checkmate" | "no-moves" };
    case "winCapturing":
      return { id, kind: "winCapturing", piece: f("PIECE") };
    case "winReaching":
      return { id, kind: "winReaching", squares: words(f("SQUARES")), piece: f("PIECE") };
    case "draw":
      return { id, kind: "draw" };
  }
  return null;
}

const MOVES = new Set(["step", "slide", "leap", "royal", "promote"].map((t) => PREFIX + t));

/**
 * The workspace as an outline: every stack, top to bottom. Moves left outside a piece
 * aren't part of the file; they're returned so the editor can say so.
 */
export function readOutline(ws: Blockly.Workspace): { items: Item[]; loose: Blockly.Block[] } {
  const items: Item[] = [];
  const loose: Blockly.Block[] = [];
  for (const top of ws.getTopBlocks(true)) {
    for (let b: Blockly.Block | null = top; b; b = b.getNextBlock()) {
      if (MOVES.has(b.type)) {
        loose.push(b);
        continue;
      }
      const item = readItem(b);
      if (item) items.push(item);
    }
  }
  return { items, loose };
}

const DARK = Blockly.Theme.defineTheme("tempo-dark", {
  name: "tempo-dark",
  base: Blockly.Themes.Classic,
  componentStyles: {
    workspaceBackgroundColour: "#1e1d1b",
    toolboxBackgroundColour: "#2a2926",
    toolboxForegroundColour: "#ecebe6",
    flyoutBackgroundColour: "#33322e",
    flyoutForegroundColour: "#ecebe6",
    flyoutOpacity: 0.95,
    scrollbarColour: "#5a5852",
    insertionMarkerColour: "#ffffff",
  },
});

const LIGHT = Blockly.Theme.defineTheme("tempo-light", {
  name: "tempo-light",
  base: Blockly.Themes.Classic,
  componentStyles: {
    workspaceBackgroundColour: "#ffffff",
    toolboxBackgroundColour: "#f1efe9",
    toolboxForegroundColour: "#1d1c1a",
    flyoutBackgroundColour: "#e8e5dd",
    flyoutOpacity: 0.95,
  },
});

export const theme = (dark: boolean) => (dark ? DARK : LIGHT);

export { Blockly };
