// Games to start from: the example rules files, plus two starting points that only
// make sense in the playground.
import chess from "../../examples/chess.tempo?raw";
import kingOfTheHill from "../../examples/king_of_the_hill.tempo?raw";
import antichess from "../../examples/antichess.tempo?raw";
import atomic from "../../examples/atomic.tempo?raw";
import hillside from "../../examples/hillside_scramble.tempo?raw";
import mini from "./templates/mini_chess.tempo?raw";
import blank from "./templates/blank.tempo?raw";

export const EXAMPLES: { name: string; source: string }[] = [
  { name: "Chess", source: chess },
  { name: "King of the Hill", source: kingOfTheHill },
  { name: "Antichess", source: antichess },
  { name: "Atomic", source: atomic },
  { name: "Hillside Scramble", source: hillside },
  { name: "Mini Chess", source: mini },
  { name: "Blank board", source: blank },
];
