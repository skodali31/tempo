// What to tell a player whose choice of moves the rules have cut down.
import type { State } from "./tempo";

/**
 * A sentence about why the player to move has few choices, or null when nothing limits
 * them. `who` names that player: "You", "The computer", "White" or "Black".
 */
export function forcedNote(state: State, who: string): string | null {
  const reasons = new Set(state.forced);
  if (state.outcome || reasons.size === 0) return null;
  const you = who === "You";
  const is = you ? "are" : "is";
  const has = you ? "have" : "has";
  const n = state.moves.length;
  const moves = `${n} move${n === 1 ? "" : "s"}`;
  const capture = reasons.has("capture");
  const check = reasons.has("check");
  if (capture && check) {
    return n === 1
      ? `${who} ${is} in check and must capture: there's only one move.`
      : `${who} ${is} in check and must capture: ${moves} allowed.`;
  }
  if (capture) {
    return n === 1
      ? `${who} must capture, and there's only one capture to make.`
      : `${who} must capture: these rules force a capture whenever one is possible, so only these ${moves} are allowed.`;
  }
  if (check) {
    return n === 1
      ? `${who} ${is} in check, and only one move gets out of it.`
      : `${who} ${is} in check: only the ${moves} that get out of it are allowed.`;
  }
  return `${who} ${has} only one legal move.`;
}
