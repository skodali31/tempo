// The board: drag a piece to where it goes, or click it and then click the square.
import { useRef, useState, type PointerEvent } from "react";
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

const glyph = (symbol: string) => (GLYPHS[symbol] ? GLYPHS[symbol] + "\uFE0E" : symbol);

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
  // A piece being dragged: its square, where the pointer is, the square under the
  // pointer, and whether it has moved far enough to count as a drag rather than a click.
  const [drag, setDrag] = useState<{
    sq: number;
    x: number;
    y: number;
    startX: number;
    startY: number;
    size: number;
    over: number | null;
    moved: boolean;
  } | null>(null);
  // Set when a pointer action has already handled the click that follows it.
  const skipClick = useRef(false);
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

  /** Plays the move from `fromSq` to `toSq`, asking which piece if it promotes. */
  const moveTo = (fromSq: number, toSq: number) => {
    const here = from(fromSq).filter((m) => m.to === toSq);
    if (here.length === 1) {
      onMove(here[0].name);
      setSelected(null);
    } else if (here.length > 1) {
      setChoosing(here);
    }
  };

  const squareAt = (x: number, y: number): number | null => {
    const el = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-sq]");
    return el ? Number(el.dataset.sq) : null;
  };

  const pointerDown = (e: PointerEvent<HTMLButtonElement>, sq: number) => {
    skipClick.current = false;
    if (!live || e.button !== 0 || from(sq).length === 0) return;
    try {
      // Keeps the moves and the release coming here even when the pointer leaves.
      e.currentTarget.setPointerCapture(e.pointerId);
    } catch {
      // Some pointers can't be captured; the drag still works over the board.
    }
    setChoosing(null);
    // Picking up a piece selects it, so the click that follows mustn't unselect it.
    if (selected !== sq) {
      setSelected(sq);
      skipClick.current = true;
    }
    const size = e.currentTarget.getBoundingClientRect().width;
    setDrag({ sq, x: e.clientX, y: e.clientY, startX: e.clientX, startY: e.clientY, size, over: sq, moved: false });
  };

  const pointerMove = (e: PointerEvent<HTMLButtonElement>) => {
    if (!drag) return;
    const moved = drag.moved || Math.hypot(e.clientX - drag.startX, e.clientY - drag.startY) > 4;
    setDrag({ ...drag, x: e.clientX, y: e.clientY, over: squareAt(e.clientX, e.clientY), moved });
  };

  const pointerUp = (e: PointerEvent<HTMLButtonElement>) => {
    if (!drag) return;
    setDrag(null);
    if (!drag.moved) return;
    // A drag ends here; dropped anywhere but a legal square, the piece goes back.
    skipClick.current = true;
    const to = squareAt(e.clientX, e.clientY);
    if (to !== null && to !== drag.sq) moveTo(drag.sq, to);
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
        className={`board${drag?.moved ? " dragging" : ""}`}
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
              drag?.moved && sq === drag.sq && "lifted",
              drag?.moved && sq === drag.over && sq !== drag.sq && target && "over",
            ]
              .filter(Boolean)
              .join(" ");
            const piece = cell && pieces[cell.piece];
            return (
              <button
                key={sq}
                className={classes}
                data-sq={sq}
                onClick={() => {
                  if (skipClick.current) skipClick.current = false;
                  else click(sq);
                }}
                onPointerDown={(e) => pointerDown(e, sq)}
                onPointerMove={pointerMove}
                onPointerUp={pointerUp}
                onPointerCancel={() => setDrag(null)}
                aria-label={
                  squareName(sq, width) + (piece ? `, ${cell.side} ${piece.name}` : "")
                }
              >
                {piece && (
                  <span className={`piece ${cell.side}`}>
                    {glyph(piece.symbol)}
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
      {drag?.moved && board[drag.sq] && (
        <div className="ghost" style={{ left: drag.x, top: drag.y, width: drag.size, height: drag.size }} aria-hidden>
          <span className={`piece ${board[drag.sq]!.side}`}>
            {glyph(pieces[board[drag.sq]!.piece].symbol)}
          </span>
        </div>
      )}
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
