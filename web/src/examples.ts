import chess from "../../examples/chess.tempo?raw";
import kingOfTheHill from "../../examples/king_of_the_hill.tempo?raw";
import antichess from "../../examples/antichess.tempo?raw";
import atomic from "../../examples/atomic.tempo?raw";

export const EXAMPLES: { name: string; source: string }[] = [
  { name: "Chess", source: chess },
  { name: "King of the Hill", source: kingOfTheHill },
  { name: "Antichess", source: antichess },
  { name: "Atomic", source: atomic },
];
