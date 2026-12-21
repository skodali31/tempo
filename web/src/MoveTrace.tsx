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
      <svg viewBox="0 0 280 192" aria-hidden="true">
        <defs>
          <linearGradient id="trace-glass" x2="0" y2="1">
            <stop stopColor="#46434b" stopOpacity=".48" />
            <stop offset=".65" stopColor="#18171f" />
            <stop offset="1" stopColor="#39232b" />
          </linearGradient>
        </defs>
        <polygon points="6,102 140,174 274,102 274,110 140,182 6,110" fill="#21171f" stroke="#7f3442" />
        <polyline points="6,106 140,178 274,106" fill="none" stroke="#fb465e" opacity=".65" />
        <polygon points="6,102 140,30 274,102 140,174" fill="url(#trace-glass)" stroke="#70626a" />
        <g key={state.history.length + ":" + replay}>
          {state.board.map((cell, i) => {
            const { x, y } = point(i);
            const distance = Math.hypot(x - end.x, (y - end.y) * 1.85);
            return (
              <g key={i}>
                {(i < width || i % width === 0) && (
                  <>
                    {i < width && <path d={`M${x} ${y}l${flipped ? -124 : 124} ${flipped ? 67 : -67}`} />}
                    {i % width === 0 && <path d={`M${x} ${y}l${flipped ? -124 : 124} ${flipped ? -67 : 67}`} />}
                  </>
                )}
                <circle
                  className={last ? "trace-node" : undefined}
                  style={last ? { animationDelay: 475 + distance * 2.4 + "ms" } : undefined}
                  cx={x}
                  cy={y}
                  r={cell ? 2.9 : 1.25}
                  fill={cell?.side === "white" ? "#f9f1e1" : cell ? "#91929b" : "#53535a"}
                />
              </g>
            );
          })}
        </g>
        {last && (
          <g key={state.history.length + "-" + replay} className="flight">
            <g transform={`translate(${end.x} ${end.y})`}>
              <ellipse className="trace-wave" rx="32" ry="17" stroke="#ff7582" fill="none" />
              <polygon points="-16,0 0,-9 16,0 0,9" fill="#ff33494d" stroke="#ff7082" />
            </g>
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
