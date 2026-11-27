// The board: click a piece to see where it can go, click a square to move there.
import { useState } from "react";
import { squareName, type Move, type State } from "./tempo";

// Chess symbols get chess glyphs (with U+FE0E so they never turn into emoji); any other
// piece shows its letter.
const GLYPHS: Record<string, string> = {
  K: "♚",
  Q: "♛",
  R: "♜",
  B: "♝",
  N: "♞",
  P: "♟",
};

interface Props {
  state: State;
  flipped: boolean;
  /** Greyed out while the rules file has errors. */
  stale: boolean;
  onMove(name: string): void;
}

export function Board({ state, flipped, stale, onMove }: Props) {
  const [selected, setSelected] = useState<number | null>(null);
  const [choosing, setChoosing] = useState<Move[] | null>(null);
  const { width, height, board, pieces, moves, last, turn } = state;
  const live = !stale && !state.outcome;

  const from = (sq: number) => moves.filter((m) => m.from === sq);
  const targets = selected === null ? [] : from(selected);

  const click = (sq: number) => {
    setChoosing(null);
    if (!live) return;
    const here = targets.filter((m) => m.to === sq);
    if (here.length === 1) {
      onMove(here[0].name);
      setSelected(null);
    } else if (here.length > 1) {
      setChoosing(here);
    } else if (from(sq).length > 0) {
      setSelected(sq === selected ? null : sq);
    } else {
      setSelected(null);
    }
  };

  // A royal piece in check is marked.
  const checked =
    state.check &&
    board.findIndex((c) => c && c.side === turn && pieces[c.piece].royal);

  const rows = Array.from({ length: height }, (_, i) => (flipped ? i : height - 1 - i));
  const cols = Array.from({ length: width }, (_, i) => (flipped ? width - 1 - i : i));

  return (
    <div className={`board-wrap${stale ? " stale" : ""}`}>
      <div
        className="board"
        style={{ gridTemplateColumns: `repeat(${width}, 1fr)`, aspectRatio: `${width} / ${height}` }}
        role="grid"
        aria-label={`${state.name} board`}
      >
        {rows.map((rank) =>
          cols.map((file) => {
            const sq = rank * width + file;
            const cell = board[sq];
            const target = targets.find((m) => m.to === sq);
            const classes = [
              "sq",
              (rank + file) % 2 === 0 ? "dark" : "light",
              sq === selected && "selected",
              last && (sq === last.from || sq === last.to) && "last",
              sq === checked && "checked",
              target && (target.capture ? "capture" : "target"),
              live && cell?.side === turn && from(sq).length > 0 && "movable",
            ]
              .filter(Boolean)
              .join(" ");
            const piece = cell && pieces[cell.piece];
            return (
              <button
                key={sq}
                className={classes}
                onClick={() => click(sq)}
                aria-label={
                  squareName(sq, width) + (piece ? `, ${cell.side} ${piece.name}` : "")
                }
              >
                {piece && (
                  <span className={`piece ${cell.side}`}>
                    {GLYPHS[piece.symbol] ? GLYPHS[piece.symbol] + "︎" : piece.symbol}
                  </span>
                )}
                {file === cols[0] && <span className="coord rank">{rank + 1}</span>}
                {rank === rows[height - 1] && (
                  <span className="coord file">{String.fromCharCode(97 + file)}</span>
                )}
              </button>
            );
          }),
        )}
      </div>
      {choosing && (
        <div className="promote" role="dialog" aria-label="Promote to">
          <span>Promote to</span>
          {choosing.map((m) => (
            <button
              key={m.name}
              onClick={() => {
                onMove(m.name);
                setChoosing(null);
                setSelected(null);
              }}
            >
              {pieces[m.promotion!].name}
            </button>
          ))}
          <button className="quiet" onClick={() => setChoosing(null)}>
            Cancel
          </button>
        </div>
      )}
    </div>
  );
}
