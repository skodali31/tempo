import { useState } from "react";
import { squareName, type State } from "./tempo";

// Fold the board into a shallow diamond so even tall variants fit the sidebar.
export function MoveTrace({ state, flipped }: { state: State; flipped: boolean }) {
  const [replay, setReplay] = useState(0);
  const { width, height, last } = state;
  const point = (sq: number) => {
    const u = (sq % width) / Math.max(1, width - 1) - 0.5;
    const v = Math.floor(sq / width) / Math.max(1, height - 1) - 0.5;
    const direction = flipped ? -1 : 1;
    return { x: 140 + direction * (u + v) * 124, y: 102 + direction * (u - v) * 67 };
  };
  const start = point(last?.from ?? 0);
  const end = point(last?.to ?? 0);
  const arc = `M${start.x} ${start.y} Q${(start.x + end.x) / 2} ${Math.min(start.y, end.y) - 55} ${end.x} ${end.y}`;
  const label = last ? squareName(last.from, width) + " → " + squareName(last.to, width) : "Start";
  return (
    <button
      className="trace"
      disabled={!last}
      aria-label={last ? "Replay move " + label : label}
      onClick={() => setReplay((n) => n + 1)}
    >
      <span>
        Move trace <strong>{label}</strong>
      </span>
      <svg viewBox="0 0 280 184" aria-hidden="true">
        {state.board.map((cell, i) => {
          const { x, y } = point(i);
          return (
            <g key={i}>
              {(i < width || i % width === 0) && (
                <>
                  {i < width && <path d={`M${x} ${y}l${flipped ? -124 : 124} ${flipped ? 67 : -67}`} />}
                  {i % width === 0 && <path d={`M${x} ${y}l${flipped ? -124 : 124} ${flipped ? -67 : 67}`} />}
                </>
              )}
              <circle
                cx={x}
                cy={y}
                r={cell ? 2.9 : 1.25}
                fill={cell?.side === "white" ? "#f9f1e1" : cell ? "#91929b" : "#53535a"}
              />
            </g>
          );
        })}
        {last && (
          <g key={state.history.length + "-" + replay} className="flight">
            <circle cx={start.x} cy={start.y} r="4" stroke="#ff7985" fill="#27171d" />
            <path d={arc} pathLength="1" />
            <circle className="traveler" r="3.8" fill="#fff5ec" style={{ offsetPath: `path("${arc}")` }} />
            <circle cx={end.x} cy={end.y} r="6" fill="#f34052" stroke="#fff5ec" />
            <circle className="beacon" cx={end.x} cy={end.y} r="11" fill="none" stroke="#fa5564" />
          </g>
        )}
      </svg>
    </button>
  );
}
