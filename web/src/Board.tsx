// The board: drag a piece to where it goes, or click it and then click the square.
import {
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent,
  type PointerEvent,
} from "react";
import { Glyph } from "./glyphs";
import { squareName, type Move, type State } from "./tempo";

import { matches, project, type Premove } from "./premoves";

interface Props {
  queue: Premove[];
  player: State["turn"] | null;
  onQueueInput: () => void;
  onPremove?: (move: Premove) => void;
  clearPremove: () => void;
  onInvalid: () => void;
  state: State;
  rules: string;
  flipped: boolean;
  /** Greyed out while the rules file has errors. */
  stale: boolean;
  /** True while the computer is choosing its move: the board looks the same but can't be moved. */
  waiting?: boolean;
  /** Rings the pieces that can move, because the rules leave only a few moves. */
  forced?: boolean;
  onMove(name: string): void;
  /** What the end screen says when the game is over. */
  ending?: Ending | null;
  /** Starts the game again, from the end screen. */
  onPlayAgain?(): void;
}

export interface Ending {
  title: string;
  detail: string;
  /** The losing side, whose king tips over; none for a draw. */
  loser: "white" | "black" | null;
}

// The board is drawn afresh after every move, so these remember, across boards, how many
// moves the last one showed and whether its move was made by dragging.
let shownMoves = -1;
let dropped = false;

export function Board({
  state,
  queue,
  player,
  onQueueInput,
  onPremove,
  clearPremove,
  onInvalid,
  rules,
  flipped,
  stale,
  waiting = false,
  forced = false,
  onMove,
  ending,
  onPlayAgain,
}: Props) {
  type Mark = { from: number; to: number; color: string };
  const [marks, setMarks] = useState<Mark[]>([]);
  const [drawing, setDrawing] = useState<Mark | null>(null);
  const grid = useRef<HTMLDivElement>(null);
  // Secondary clicks can be retargeted outside a square during pointer
  // capture. Cancel the native menu before it reaches the page, only here.
  useLayoutEffect(() => {
    const board = grid.current;
    if (!board) return;
    const suppressMenu = (event: MouseEvent) => {
      const box = board.getBoundingClientRect();
      const inside = event.clientX >= box.left && event.clientX < box.right &&
        event.clientY >= box.top && event.clientY < box.bottom;
      if (inside || event.composedPath().includes(board)) event.preventDefault();
    };
    window.addEventListener("contextmenu", suppressMenu, true);
    return () => window.removeEventListener("contextmenu", suppressMenu, true);
  }, []);

  const previousRules = useRef(rules);
  useEffect(() => {
    const before = previousRules.current;
    previousRules.current = rules;
    if (rules === before || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const definitions = (text: string) =>
      new Map(Array.from(text.matchAll(/^[ \t]*piece\s+([\w-]+)\s+[^{}]+\{[^}]*\}/gm), (m) => [m[1], m[0]]));
    const old = definitions(before);
    const current = definitions(rules);
    state.board.forEach((cell, index) => {
      if (!cell) return;
      const name = state.pieces[cell.piece].name;
      if (old.get(name) !== current.get(name)) {
        grid.current
          ?.querySelector(`[data-sq="${index}"] .piece`)
          ?.animate([{ offset: 0.45, filter: "brightness(1.6) drop-shadow(0 0 6px #ff8894)" }], 440);
      }
    });
  }, [rules, state]);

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
  const { width, height, pieces, moves, last, turn } = state;
  const premove = queue[0];
  const board = onPremove && premove ? project(state.board, queue) : state.board;
  const numbered = new Map(queue.map(({ to }, i) => [to, i + 1]));
  const live = !stale && !waiting && !state.outcome && !premove;
  const queueing = !!onPremove && !stale && !state.outcome;
  useEffect(() => {
    setSelected(null);
    setDrag(null);
  }, [queueing, queue.length]);
  const own = (sq: number) => board[sq]?.side === player;

  // Only the resulting position knows whether the queued move is legal, including
  // checks, forced captures, promotions and user-defined pieces.
  useEffect(() => {
    if (!premove || waiting || stale || choosing) return;
    const legal = matches(moves, premove);
    if (state.outcome || !legal.length) {
      if (state.outcome) clearPremove();
      else onInvalid();
      return;
    }
    if (legal.length > 1) {
      setChoosing(legal);
      return;
    }
    const timer = setTimeout(() => onMove(legal[0].name), 180);
    return () => clearTimeout(timer);
  }, [premove, waiting, stale, choosing, moves, state.outcome, clearPremove, onInvalid, onMove]);

  useEffect(() => {
    if ((!queueing && !premove) || choosing) return;
    const escape = (e: globalThis.KeyboardEvent) => {
      if (e.key !== "Escape") return;
      setSelected(null);
      setDrag(null);
      clearPremove();
    };
    window.addEventListener("keydown", escape);
    return () => window.removeEventListener("keydown", escape);
  }, [queueing, premove, choosing, clearPremove]);

  // A move just made by a click, or by the computer, slides its piece from where it was.
  // A dragged piece is already where it lands, and taking back or starting over doesn't
  // slide anything.
  const [pulse] = useState(() => last !== null && state.history.length === shownMoves + 1);
  const [slides] = useState(() => !dropped && pulse);
  useEffect(() => {
    shownMoves = state.history.length;
    dropped = false;
  }, [state.history.length]);

  const from = (sq: number) => moves.filter((m) => m.from === sq);
  // Shown until a piece is picked up, so the hint never hides the moves of a chosen piece.
  const hint = forced && live && selected === null && !drag?.moved;
  const targets = !live || selected === null ? [] : from(selected);

  const click = (sq: number) => {
    setChoosing(null);
    if (queueing) {
      onQueueInput();
      // A friendly target can be captured before this recapture runs.
      if (selected !== null && selected !== sq) onPremove({ from: selected, to: sq });
      setSelected(selected === null && own(sq) ? sq : null);
      return;
    }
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
    dropped = here.length > 0;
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
    // macOS may report Control-click as a primary mouse button.
    const controlClick = e.button === 0 && e.ctrlKey && e.pointerType === "mouse";
    if (e.button === 2 || controlClick) {
      e.preventDefault();
      skipClick.current = controlClick;
      try {
        e.currentTarget.setPointerCapture(e.pointerId);
      } catch {
        // Pointer events still reach the squares under the cursor.
      }
      const color = e.shiftKey ? "#73d89e" : e.altKey ? "#78baff" : e.ctrlKey && !controlClick ? "#ffbf59" : "#f34154";
      setDrawing({ from: sq, to: sq, color });
      return;
    }
    if (e.button !== 0) return;
    setMarks([]);
    if (queueing) {
      if (!own(sq)) return;
      onQueueInput();
    } else if (!live || from(sq).length === 0) return;
    try {
      // Keeps the moves and the release coming here even when the pointer leaves.
      e.currentTarget.setPointerCapture(e.pointerId);
    } catch {
      // Some pointers can't be captured; the drag still works over the board.
    }
    setChoosing(null);
    // Picking up a piece selects it, so the click that follows mustn't unselect it.
    if (selected !== sq && (!queueing || selected === null)) {
      setSelected(sq);
      skipClick.current = true;
    }
    const size = e.currentTarget.getBoundingClientRect().width;
    setDrag({ sq, x: e.clientX, y: e.clientY, startX: e.clientX, startY: e.clientY, size, over: sq, moved: false });
  };

  const pointerMove = (e: PointerEvent<HTMLButtonElement>) => {
    if (drawing) {
      const to = squareAt(e.clientX, e.clientY);
      if (to !== null && to !== drawing.to) setDrawing({ ...drawing, to });
      return;
    }
    if (!drag) return;
    const moved = drag.moved || Math.hypot(e.clientX - drag.startX, e.clientY - drag.startY) > 4;
    setDrag({ ...drag, x: e.clientX, y: e.clientY, over: squareAt(e.clientX, e.clientY), moved });
  };

  const pointerUp = (e: PointerEvent<HTMLButtonElement>) => {
    if (drawing) {
      setDrawing(null);
      const to = squareAt(e.clientX, e.clientY);
      if (to === null) return;
      if (to === drawing.from && (queue.length || selected !== null)) {
        clearPremove();
        setSelected(null);
        return;
      }
      const other = marks.filter((m) => m.from !== drawing.from || m.to !== to);
      const repeated = marks.some((m) => m.from === drawing.from && m.to === to && m.color === drawing.color);
      setMarks(repeated ? other : [...other, { ...drawing, to }]);
      return;
    }
    if (!drag) return;
    setDrag(null);
    if (!drag.moved) return;
    // A drag ends here; dropped anywhere but a legal square, the piece goes back.
    skipClick.current = true;
    const to = squareAt(e.clientX, e.clientY);
    if (queueing) {
      onQueueInput();
      if (to !== null && to !== drag.sq) onPremove({ from: drag.sq, to });
      setSelected(null);
    } else if (live && to !== null && to !== drag.sq) moveTo(drag.sq, to);
  };

  const cancelPromotion = () => {
    if (premove) clearPremove();
    dropped = false;
    setChoosing(null);
  };

  // A royal piece in check is marked.
  const checked = state.check && board.findIndex((c) => c && c.side === turn && pieces[c.piece].royal);

  const rows = Array.from({ length: height }, (_, i) => (flipped ? i : height - 1 - i));
  const cols = Array.from({ length: width }, (_, i) => (flipped ? width - 1 - i : i));

  // How far, in squares as drawn, the last move's piece travelled.
  const at = (sq: number) => [cols.indexOf(sq % width), rows.indexOf(Math.floor(sq / width))];
  const slide =
    slides && last
      ? ({ "--dx": at(last.from)[0] - at(last.to)[0], "--dy": at(last.from)[1] - at(last.to)[1] } as CSSProperties)
      : undefined;

  return (
    <div className={`board-wrap${stale ? " stale" : ""}`}>
      <div
        className={`board${drag?.moved ? " dragging" : ""}`}
        style={{ gridTemplateColumns: `repeat(${width}, 1fr)`, aspectRatio: `${width} / ${height}` }}
        ref={grid}
        onDragStart={(e) => e.preventDefault()}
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
              (premove?.from === sq || numbered.has(sq)) && "queued",
              queueing && own(sq) && "movable",
              last && (sq === last.from || sq === last.to) && "last",
              sq === checked && "checked",
              slide && sq === last!.to && "arrived",
              choosing && sq === choosing[0].to && "promoting",
              target && (target.capture ? "capture" : "target"),
              live && cell?.side === turn && from(sq).length > 0 && "movable",
              drag?.moved && sq === drag.sq && "lifted",
              drag?.moved && sq === drag.over && sq !== drag.sq && target && "over",
              hint && cell?.side === turn && from(sq).length > 0 && "forced",
              hint && moves.length === 1 && moves[0].to === sq && "forced-to",
            ]
              .filter(Boolean)
              .join(" ");
            // A single wave across the two axes of the landing square.
            const distance =
              pulse && last
                ? Math.abs(file - (last.to % width)) + Math.abs(rank - Math.floor(last.to / width))
                : Infinity;
            const piece = cell && pieces[cell.piece];
            return (
              <button
                key={sq}
                className={classes}
                style={slide && sq === last!.to ? slide : undefined}
                data-sq={sq}
                onClick={() => {
                  if (skipClick.current) skipClick.current = false;
                  else click(sq);
                }}
                onPointerDown={(e) => pointerDown(e, sq)}
                onPointerMove={pointerMove}
                onPointerUp={pointerUp}
                onPointerCancel={() => {
                  setDrag(null);
                  setDrawing(null);
                }}
                aria-label={squareName(sq, width) + (piece ? `, ${cell.side} ${piece.name}` : "")}
              >
                {target && <span className="move-ring" aria-hidden />}
                {distance < 4 && (
                  <span
                    aria-hidden
                    className="impact"
                    style={{ animationDelay: (slides ? 140 : 0) + distance * 48 + "ms", opacity: 1 / (distance + 1) }}
                  />
                )}
                {piece && <Glyph piece={piece} side={cell.side} />}
                {numbered.has(sq) && <span className="order-badge">{numbered.get(sq)}</span>}
                {file === cols[0] && <span className="coord rank">{rank + 1}</span>}
                {rank === rows[height - 1] && <span className="coord file">{String.fromCharCode(97 + file)}</span>}
              </button>
            );
          }),
        )}
      </div>
      {(marks.length > 0 || drawing) && (
        <svg className="annotations" viewBox={`0 0 ${width} ${height}`} aria-hidden>
          {(drawing ? [...marks, drawing] : marks).map(({ from, to, color }, i) => {
            const [x, y] = at(from);
            const [u, v] = at(to);
            if (from === to)
              return (
                <rect
                  key={i}
                  x={x + 0.04}
                  y={y + 0.04}
                  width=".92"
                  height=".92"
                  rx=".05"
                  fill={color}
                  fillOpacity=".38"
                  stroke={color}
                  strokeWidth=".06"
                />
              );
            const length = Math.hypot(u - x, v - y);
            const angle = (Math.atan2(v - y, u - x) * 180) / Math.PI;
            return (
              <path
                key={i}
                transform={`translate(${x + 0.5} ${y + 0.5}) rotate(${angle})`}
                fill={color}
                opacity=".9"
                d={`M0 -.085 H${length - 0.37} V-.25 L${length + 0.05} 0 l-.42 .25 V.085 H0Z`}
              />
            );
          })}
        </svg>
      )}
      {drag?.moved && board[drag.sq] && (
        <div className="ghost" style={{ left: drag.x, top: drag.y, width: drag.size, height: drag.size }} aria-hidden>
          <Glyph piece={pieces[board[drag.sq]!.piece]} side={board[drag.sq]!.side} />
        </div>
      )}
      {choosing && (
        <Promotion
          choices={choosing}
          state={state}
          at={at(choosing[0].to)}
          onChoose={(m) => {
            onMove(m.name);
            setChoosing(null);
            setSelected(null);
          }}
          onCancel={cancelPromotion}
        />
      )}
      {ending && !stale && <EndScreen ending={ending} state={state} onPlayAgain={onPlayAgain} />}
    </div>
  );
}

/** Choosing what a promoting piece becomes: a card beside the square, one tile per piece. */
function Promotion({
  choices,
  state,
  at: [col, row],
  onChoose,
  onCancel,
}: {
  choices: Move[];
  state: State;
  at: number[];
  onChoose(m: Move): void;
  onCancel(): void;
}) {
  const card = useRef<HTMLDivElement>(null);
  // Where the card sits, and where on it the square is, so it grows out of the square.
  const [place, setPlace] = useState<{ left: number; origin: number } | null>(null);
  const side = state.turn;
  // Below the square when it's in the top half of the board, above it otherwise.
  const below = row < state.height / 2;

  // Centred on the square's column, but kept inside the board.
  useLayoutEffect(() => {
    const el = card.current;
    const board = el?.parentElement;
    if (!el || !board) return;
    const width = board.clientWidth;
    const centre = ((col + 0.5) / state.width) * width;
    const left = Math.max(6, Math.min(width - el.offsetWidth - 6, centre - el.offsetWidth / 2));
    setPlace({ left, origin: centre - left });
    el.querySelector<HTMLButtonElement>(".promote-tile")?.focus();
  }, [col, state.width]);

  const keys = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      e.preventDefault();
      onCancel();
      return;
    }
    const step =
      e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : e.key === "ArrowLeft" || e.key === "ArrowUp" ? -1 : 0;
    if (!step) return;
    e.preventDefault();
    const tiles = [...(card.current?.querySelectorAll<HTMLButtonElement>(".promote-tile") ?? [])];
    const i = tiles.indexOf(document.activeElement as HTMLButtonElement);
    tiles[(i + step + tiles.length) % tiles.length]?.focus();
  };

  const edge = `${((below ? row + 1 : state.height - row) / state.height) * 100}%`;
  const origin = `${place ? `${place.origin}px` : "50%"} ${below ? "top" : "bottom"}`;
  return (
    <>
      <div className="promote-scrim" onClick={onCancel} aria-hidden />
      <div
        ref={card}
        className="promote"
        role="dialog"
        aria-label="Promote to"
        onKeyDown={keys}
        style={{
          left: place?.left ?? "50%",
          visibility: place ? undefined : "hidden",
          [below ? "top" : "bottom"]: `calc(${edge} + 6px)`,
          transformOrigin: origin,
        }}
      >
        <div className="promote-head">
          <span>Promote to</span>
          <button className="promote-close" onClick={onCancel} aria-label="Cancel">
            <svg viewBox="0 0 12 12" width="10" height="10" aria-hidden="true">
              <path d="M2 2l8 8M10 2l-8 8" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" />
            </svg>
          </button>
        </div>
        <div className="promote-tiles">
          {choices.map((m) => {
            const piece = state.pieces[m.promotion!];
            return (
              <button key={m.name} className="promote-tile" onClick={() => onChoose(m)} aria-label={piece.name}>
                <span className="promote-face">
                  <Glyph piece={piece} side={side} />
                </span>
                <span className="promote-name">{piece.name}</span>
              </button>
            );
          })}
        </div>
      </div>
    </>
  );
}

/** Over the board when the game ends: who won and how, with the loser's king tipped over. */
function EndScreen({ ending, state, onPlayAgain }: { ending: Ending; state: State; onPlayAgain?(): void }) {
  const [open, setOpen] = useState(true);
  const again = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (open) again.current?.focus({ preventScroll: true });
  }, [open]);
  if (!open) return null;

  // The piece that stands for each side: its royal piece, or failing that its king.
  const king = state.pieces.find((p) => p.royal) ?? state.pieces.find((p) => p.name === "king");
  return (
    <div
      className="end-scrim"
      onKeyDown={(e) => {
        if (e.key === "Escape") setOpen(false);
      }}
    >
      <div className="end-card" role="dialog" aria-labelledby="end-title" aria-describedby="end-detail">
        {king && (
          <div className="end-kings" aria-hidden>
            {ending.loser ? (
              <span className="end-king fallen">
                <Glyph piece={king} side={ending.loser} />
              </span>
            ) : (
              <>
                <span className="end-king">
                  <Glyph piece={king} side="white" />
                </span>
                <span className="end-king">
                  <Glyph piece={king} side="black" />
                </span>
              </>
            )}
          </div>
        )}
        <h3 id="end-title">{ending.title}</h3>
        <p id="end-detail">{ending.detail}</p>
        <div className="end-actions">
          <button className="btn" onClick={() => setOpen(false)}>
            View board
          </button>
          {onPlayAgain && (
            <button ref={again} className="btn prominent" onClick={onPlayAgain}>
              Play again
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
