import type { Move, State } from "./tempo";

export type Premove = Pick<Move, "from" | "to">;

// The preview only projects the player's intentions. The engine validates each
// step on the real board after the intervening reply, including variant rules.
export function project(board: State["board"], queue: Premove[]) {
  const preview = board.slice();
  for (const { from, to } of queue) {
    if (!preview[from]) continue;
    preview[to] = preview[from];
    preview[from] = null;
  }
  return preview;
}

export function matches(moves: Move[], next: Premove) {
  return moves.filter((move) => move.from === next.from && move.to === next.to);
}
