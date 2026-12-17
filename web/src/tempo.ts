// Typed access to Tempo's WebAssembly build (crates/web).
import init, { Game, check, outline } from "./wasm/tempo_web.js";
import type { Item } from "./outline";

export type Side = "white" | "black";

export interface Piece {
  name: string;
  symbol: string;
  royal: boolean;
  /** What the computer thinks it's worth, a pawn being about 100. */
  value: number;
}

export interface Move {
  /** Like `e2e4`, with the new piece's letter after a promotion: `e7e8q`. */
  name: string;
  from: number;
  to: number;
  /** Index into `pieces` of the piece a promotion makes. */
  promotion: number | null;
  capture: boolean;
}

/** Squares are numbered `rank * width + file`, starting from White's corner a1. */
export interface State {
  name: string;
  width: number;
  height: number;
  turn: Side;
  board: ({ side: Side; piece: number } | null)[];
  pieces: Piece[];
  moves: Move[];
  history: string[];
  last: Move | null;
  check: boolean;
  outcome: {
    winner: Side | null;
    /** How it ended, for the end screen's headline. */
    reason: "checkmate" | "no-moves" | "captured" | "reached" | "stalemate" | "repetition" | "fifty-moves";
    text: string;
  } | null;
  /** The pieces each side has lost since the start (indexes into `pieces`), most valuable first. */
  lost: Record<Side, number[]>;
  /** Whether being ahead in material counts; not in games won by running out of moves. */
  material: boolean;
  /** Why the player to move has fewer choices than usual: a capture is forced, they're in
   * check, or there's only one legal move. Empty when nothing limits them. */
  forced: ("capture" | "check" | "only")[];
}

/** A problem in a rules file. Lines and columns start at 1. */
export interface Problem {
  message: string;
  line: number;
  col: number;
  endLine: number;
  endCol: number;
  label: string | null;
  help: string | null;
  /** The full message, as the command line prints it. */
  rendered: string;
}

export type Compiled =
  | { ok: true; game: Game; ms: number }
  | { ok: false; problems: Problem[]; ms: number };

export const ready: Promise<unknown> = init();

/** Compiles a rules file into a game, timing it. */
export function compile(source: string): Compiled {
  const start = performance.now();
  try {
    const game = new Game(source);
    return { ok: true, game, ms: performance.now() - start };
  } catch (e) {
    const problems: Problem[] = typeof e === "string" ? JSON.parse(e) : [];
    return { ok: false, problems, ms: performance.now() - start };
  }
}

export function problems(source: string): Problem[] {
  return JSON.parse(check(source));
}

/** A rules file as an outline for the builder, or the syntax error in the way. */
export function outlineOf(source: string): { ok: true; items: Item[] } | { ok: false; problems: Problem[] } {
  try {
    return { ok: true, items: JSON.parse(outline(source)) };
  } catch (e) {
    return { ok: false, problems: typeof e === "string" ? JSON.parse(e) : [] };
  }
}

export function stateOf(game: Game): State {
  return JSON.parse(game.state());
}

export function squareName(sq: number, width: number): string {
  return String.fromCharCode(97 + (sq % width)) + (Math.floor(sq / width) + 1);
}

export type { Game };
