// A strip along one edge of the board for one player: the pieces they've taken, and how
// far ahead they are in material, counted with the same piece values the computer uses.
import { Glyph } from "./glyphs";
import type { Side, State } from "./tempo";

export function Material({
  state,
  side,
  label,
  clock,
}: {
  clock?: React.ReactNode;
  state: State;
  side: Side;
  label: string;
}) {
  const other: Side = side === "white" ? "black" : "white";
  // What this player has taken is what the other one has lost.
  const taken = state.lost[other];
  const total = (s: Side) =>
    state.board.reduce((sum, c) => (c && c.side === s ? sum + state.pieces[c.piece].value : sum), 0);
  const lead = Math.round((total(side) - total(other)) / 100);
  const names = taken.map((i) => state.pieces[i].name).join(", ");
  return (
    <div className={`material${state.turn === side && !state.outcome ? " to-move" : ""}`}>
      <span className={`turn ${side}`} />
      <span className="who">{label}</span>
      {taken.length > 0 && (
        <span className="taken" title={`Taken: ${names}`} aria-label={`${label} has taken: ${names}`}>
          {taken.map((i, k) => (
            <Glyph key={k} piece={state.pieces[i]} side={other} className="taken-piece" />
          ))}
        </span>
      )}
      {state.material && lead > 0 && (
        <span className="lead" title="How far ahead in material, with a pawn worth 1">
          +{lead}
        </span>
      )}
      {clock}
    </div>
  );
}
