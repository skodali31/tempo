// The logic behind the visual builder, kept apart from the page so it can be tested.
// The builder edits the same outline the text turns into (see outline.ts), and every
// change is written back out as a rules file, so the text stays the single source of truth.
import type { Item, Mode, Statement } from "./outline";

/** One way along a line, mirrored left and right, as the language names them. */
export type Ray = "forward" | "backward" | "sideways" | "forward-diagonal" | "backward-diagonal";

export const RAYS: Ray[] = ["forward", "backward", "sideways", "forward-diagonal", "backward-diagonal"];

const GROUPS: Record<string, Ray[]> = {
  orthogonal: ["forward", "backward", "sideways"],
  diagonal: ["forward-diagonal", "backward-diagonal"],
  all: RAYS,
  ...Object.fromEntries(RAYS.map((r) => [r, [r]])),
};

const VECTORS: Record<Ray, [number, number][]> = {
  forward: [[0, 1]],
  backward: [[0, -1]],
  sideways: [[1, 0], [-1, 0]],
  "forward-diagonal": [[1, 1], [-1, 1]],
  "backward-diagonal": [[1, -1], [-1, -1]],
};

/** How far the move grid reaches from the piece in the middle. */
export const REACH = 4;

/**
 * A single move, the smallest thing the move grid edits. Statements like `slide all`
 * become several of these, and they're grouped back into statements when written.
 */
export type Atom = { mode: Mode; fromRank: number | null } & (
  | { kind: "step"; ray: Ray; distance: number }
  | { kind: "slide"; ray: Ray; limit: number | null }
  | { kind: "leap"; dx: number; dy: number }
);

export function atomsOf(body: Statement[]): Atom[] {
  const atoms: Atom[] = [];
  for (const s of body) {
    if (s.kind === "step" || s.kind === "slide") {
      const rays = new Set(s.dirs.flatMap((d) => GROUPS[d] ?? []));
      for (const ray of RAYS) {
        if (!rays.has(ray)) continue;
        atoms.push(
          s.kind === "step"
            ? { kind: "step", ray, distance: s.distance ?? 1, mode: s.mode, fromRank: s.fromRank }
            : { kind: "slide", ray, limit: s.limit, mode: s.mode, fromRank: s.fromRank },
        );
      }
    } else if (s.kind === "leap") {
      const [dx, dy] = [Math.abs(s.dx), Math.abs(s.dy)].sort((a, b) => a - b);
      atoms.push({ kind: "leap", dx, dy, mode: s.mode, fromRank: s.fromRank });
    }
  }
  return atoms;
}

/** The shortest list of directions that covers exactly these rays. */
function directions(rays: Set<Ray>): string[] {
  if (RAYS.every((r) => rays.has(r))) return ["all"];
  const out: string[] = [];
  for (const [group, members] of [
    ["orthogonal", GROUPS.orthogonal],
    ["diagonal", GROUPS.diagonal],
  ] as const) {
    if (members.every((r) => rays.has(r))) out.push(group);
    else out.push(...members.filter((r) => rays.has(r)));
  }
  return out;
}

/** Groups moves back into as few statements as possible, in the order they first appear. */
export function statementsOf(atoms: Atom[]): Statement[] {
  const groups = new Map<string, { first: Atom; rays: Set<Ray> }>();
  const out: (Statement | string)[] = [];
  for (const a of atoms) {
    if (a.kind === "leap") {
      out.push({ kind: "leap", dx: a.dx, dy: a.dy, mode: a.mode, fromRank: a.fromRank });
      continue;
    }
    const reach = a.kind === "step" ? a.distance : a.limit;
    const key = [a.kind, reach, a.mode, a.fromRank].join("|");
    const group = groups.get(key);
    if (group) group.rays.add(a.ray);
    else {
      groups.set(key, { first: a, rays: new Set([a.ray]) });
      out.push(key);
    }
  }
  return out.map((s) => {
    if (typeof s !== "string") return s;
    const { first: a, rays } = groups.get(s)!;
    const dirs = directions(rays);
    return a.kind === "step"
      ? { kind: "step", dirs, distance: a.distance === 1 ? null : a.distance, mode: a.mode, fromRank: a.fromRank }
      : { kind: "slide", dirs, limit: a.kind === "slide" ? a.limit : null, mode: a.mode, fromRank: a.fromRank };
  });
}

/** The squares a move reaches, as offsets with `dy` counted forward. */
export function squares(a: Atom): [number, number][] {
  if (a.kind === "leap") {
    const out = new Map<string, [number, number]>();
    for (const [x, y] of [[a.dx, a.dy], [a.dy, a.dx]])
      for (const sx of [1, -1]) for (const sy of [1, -1]) out.set(`${sx * x},${sy * y}`, [sx * x, sy * y]);
    return [...out.values()];
  }
  const far = a.kind === "step" ? [a.distance] : range(1, Math.min(a.limit ?? REACH, REACH));
  return VECTORS[a.ray].flatMap(([x, y]) => far.map((d) => [x * d, y * d] as [number, number]));
}

const range = (from: number, to: number) => Array.from({ length: to - from + 1 }, (_, i) => from + i);

export const covers = (a: Atom, dx: number, dy: number) => squares(a).some(([x, y]) => x === dx && y === dy);

/** The ray a square lies on, if it's on a straight or diagonal line from the piece. */
export function rayAt(dx: number, dy: number): Ray | null {
  if (dx === 0 && dy === 0) return null;
  if (dx === 0) return dy > 0 ? "forward" : "backward";
  if (dy === 0) return "sideways";
  if (Math.abs(dx) === Math.abs(dy)) return dy > 0 ? "forward-diagonal" : "backward-diagonal";
  return null;
}

export type Tool = "jump" | "slide";

/**
 * What clicking a square of the move grid does. A lit square is turned off (a slide is
 * cut short there, or dropped when its tip is clicked); an empty square gets a move:
 * a jump lands on that square, and a slide runs along the line up to it, or all the
 * way when it's at the edge of the grid.
 */
export function toggle(atoms: Atom[], dx: number, dy: number, tool: Tool, mode: Mode): Atom[] {
  const d = Math.max(Math.abs(dx), Math.abs(dy));
  const ray = rayAt(dx, dy);
  const hit = atoms.filter((a) => covers(a, dx, dy));
  if (hit.length > 0) {
    return atoms.flatMap((a): Atom[] => {
      if (!hit.includes(a)) return [a];
      if (a.kind === "slide" && tool === "slide" && d < Math.min(a.limit ?? REACH, REACH)) return [{ ...a, limit: d }];
      return [];
    });
  }
  const limit = d >= REACH ? null : d;
  if (tool === "slide" && ray) {
    // Stretch a slide that's already on this line rather than adding a second one.
    const same = atoms.find((a) => a.kind === "slide" && a.ray === ray && a.mode === mode && a.fromRank === null);
    if (same) return atoms.map((a) => (a === same ? { ...a, limit } : a));
    return [...atoms, { kind: "slide", ray, limit, mode, fromRank: null }];
  }
  if (ray && d === 1) return [...atoms, { kind: "step", ray, distance: 1, mode, fromRank: null }];
  const [lo, hi] = [Math.abs(dx), Math.abs(dy)].sort((a, b) => a - b);
  return [...atoms, { kind: "leap", dx: lo, dy: hi, mode, fromRank: null }];
}

/** Replaces a piece's moves, keeping its other lines (royal, promotion, comments). */
export function withMoves(body: Statement[], atoms: Atom[]): Statement[] {
  const isMove = (s: Statement) => s.kind === "step" || s.kind === "slide" || s.kind === "leap";
  let at = body.findIndex(isMove);
  if (at < 0) at = body.findIndex((s) => s.kind !== "comment");
  if (at < 0) at = body.length;
  return [...body.slice(0, at), ...statementsOf(atoms), ...body.slice(at).filter((s) => !isMove(s))];
}

// The starting position

/** A square's contents: a piece letter, capital for White, or null. */
export type Cell = string | null;

/** Reads a setup string into cells numbered `rank * width + file` from a1. */
export function readSetup(text: string, width: number, height: number): Cell[] {
  const cells: Cell[] = Array(width * height).fill(null);
  text.split("/").forEach((row, i) => {
    const rank = height - 1 - i;
    if (rank < 0) return;
    let file = 0;
    for (const [run] of row.matchAll(/\d+|[A-Za-z]/g)) {
      if (/\d/.test(run)) file += Number(run);
      else {
        if (file < width) cells[rank * width + file] = run;
        file++;
      }
    }
  });
  return cells;
}

export function writeSetup(cells: Cell[], width: number, height: number): string {
  const rows: string[] = [];
  for (let rank = height - 1; rank >= 0; rank--) {
    let row = "";
    let empty = 0;
    for (let file = 0; file < width; file++) {
      const c = cells[rank * width + file];
      if (!c) empty++;
      else {
        row += (empty || "") + c;
        empty = 0;
      }
    }
    rows.push(row + (empty || ""));
  }
  return rows.join("/");
}

/**
 * Fits a position onto a resized board. The bottom half stays at the bottom and the top
 * half at the top, so both armies survive a board getting shorter or taller.
 */
export function resizeSetup(cells: Cell[], w: number, h: number, width: number, height: number): Cell[] {
  const out: Cell[] = Array(width * height).fill(null);
  for (let rank = 0; rank < h; rank++) {
    const to = rank < h / 2 ? rank : rank - h + height;
    if (to < 0 || to >= height) continue;
    for (let file = 0; file < Math.min(w, width); file++) {
      const c = cells[rank * w + file];
      if (c && !out[to * width + file]) out[to * width + file] = c;
    }
  }
  return out;
}

export const squareName = (sq: number, width: number) =>
  String.fromCharCode(97 + (sq % width)) + (Math.floor(sq / width) + 1);

export function squareIndex(name: string, width: number): number | null {
  const m = /^([a-p])(\d+)$/.exec(name);
  if (!m) return null;
  const file = m[1].charCodeAt(0) - 97;
  const rank = Number(m[2]) - 1;
  return file < width ? rank * width + file : null;
}

// Editing the outline

type Piece = Extract<Item, { kind: "piece" }>;

export const pieceList = (items: Item[]) => items.filter((x): x is Piece => x.kind === "piece");

export function boardOf(items: Item[]): { width: number; height: number } {
  const b = items.find((x) => x.kind === "board");
  return b && b.kind === "board" ? b : { width: 8, height: 8 };
}

export function setupOf(items: Item[]): Cell[] {
  const { width, height } = boardOf(items);
  const s = items.find((x) => x.kind === "setup");
  return readSetup(s && s.kind === "setup" ? s.text : "", width, height);
}

export function withSetup(items: Item[], cells: Cell[]): Item[] {
  const { width, height } = boardOf(items);
  const text = writeSetup(cells, width, height);
  return items.some((x) => x.kind === "setup")
    ? items.map((x) => (x.kind === "setup" ? { ...x, text } : x))
    : insert(items, { kind: "setup", text });
}

const ORDER = ["game", "board", "piece", "setup", "castle", "rule", "end"];

function rank(item: Item): number {
  const kind = item.kind === "explosions" ? "rule" : item.kind.startsWith("win") || item.kind === "draw" ? "end" : item.kind;
  return ORDER.indexOf(kind);
}

/** Adds an item where it belongs: after the last item of its kind or of an earlier kind. */
export function insert(items: Item[], item: Item): Item[] {
  let at = items.length;
  for (let i = items.length - 1; i >= 0; i--) {
    if (items[i].kind !== "comment" && rank(items[i]) <= rank(item)) {
      at = i + 1;
      break;
    }
    if (i === 0) at = 0;
  }
  return [...items.slice(0, at), item, ...items.slice(at)];
}

/** Renames a piece everywhere it's mentioned. */
export function renamePiece(items: Item[], from: string, to: string): Item[] {
  const swap = (n: string) => (n === from ? to : n);
  return items.map((x): Item => {
    switch (x.kind) {
      case "piece":
        return {
          ...x,
          name: swap(x.name),
          body: x.body.map((s) => (s.kind === "promote" ? { ...s, to: s.to.map(swap) } : s)),
        };
      case "winCapturing":
      case "winReaching":
        return { ...x, piece: swap(x.piece) };
      case "explosions":
        return { ...x, spare: x.spare.map(swap) };
      default:
        return x;
    }
  });
}

/** Changes a piece's letter, moving its pieces in the setup with it. */
export function reletterPiece(items: Item[], from: string, to: string): Item[] {
  const cells = setupOf(items).map((c) =>
    c === from.toUpperCase() ? to.toUpperCase() : c === from.toLowerCase() ? to.toLowerCase() : c,
  );
  return withSetup(
    items.map((x) => (x.kind === "piece" && x.symbol === from ? { ...x, symbol: to } : x)),
    cells,
  );
}

/** Removes a piece, its pieces on the board, and every line that names it. */
export function deletePiece(items: Item[], name: string): Item[] {
  const piece = pieceList(items).find((p) => p.name === name);
  if (!piece) return items;
  const cells = setupOf(items).map((c) => (c?.toUpperCase() === piece.symbol.toUpperCase() ? null : c));
  const kept = items.flatMap((x): Item[] => {
    if (x === piece) return [];
    if (x.kind === "piece") {
      const body = x.body.flatMap((s): Statement[] => {
        if (s.kind !== "promote") return [s];
        const to = s.to.filter((n) => n !== name);
        return to.length ? [{ ...s, to }] : [];
      });
      return [{ ...x, body }];
    }
    if ((x.kind === "winCapturing" || x.kind === "winReaching") && x.piece === name) return [];
    if (x.kind === "explosions") return [{ ...x, spare: x.spare.filter((n) => n !== name) }];
    return [x];
  });
  return withSetup(kept, cells);
}

/** A new piece with a name and letter nobody's using yet, which moves like a king. */
export function newPiece(items: Item[]): Piece {
  const pieces = pieceList(items);
  const names = new Set(pieces.map((p) => p.name));
  const letters = new Set(pieces.map((p) => p.symbol.toUpperCase()));
  let n = 1;
  while (names.has(`piece${n}`)) n++;
  const symbol = [..."ACDEFGHIJLMOSTUVWXYZ", ..."ABCDEFGHIJKLMNOPQRSTUVWXYZ"].find((c) => !letters.has(c)) ?? "Z";
  return {
    kind: "piece",
    name: `piece${n}`,
    symbol,
    body: [{ kind: "step", dirs: ["all"], distance: null, mode: "", fromRank: null }],
  };
}

/** Squares a resized board can no longer hold, in castling and goal lines, are dropped. */
export function resizeBoard(items: Item[], width: number, height: number): Item[] {
  const old = boardOf(items);
  const cells = resizeSetup(setupOf(items), old.width, old.height, width, height);
  const fits = (sq: string) => {
    const i = squareIndex(sq, width);
    return i !== null && i < width * height;
  };
  const resized = items.flatMap((x): Item[] => {
    if (x.kind === "board") return [{ ...x, width, height }];
    if (x.kind === "castle") return [x.kingFrom, x.kingTo, x.rookFrom, x.rookTo].every(fits) ? [x] : [];
    if (x.kind === "winReaching") return [{ ...x, squares: x.squares.filter(fits) }];
    return [x];
  });
  return withSetup(resized, cells);
}
