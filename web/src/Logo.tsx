// Tempo's logo: a metronome with a chessboard for a base. The pendulum swings to the
// other side with every move played, so the logo keeps time with the game.

export function Logo({ beat = 0, size = 44 }: { beat?: number; size?: number }) {
  return (
    <svg className="logo" width={size} height={size} viewBox="0 0 64 64" aria-hidden>
      <defs>
        <clipPath id="logo-body">
          <path d="M23 6h18l13 50H10z" />
        </clipPath>
      </defs>
      <path d="M23 6h18l13 50H10z" className="logo-body" />
      <g clipPath="url(#logo-body)" className="logo-checks">
        {[0, 1].map((row) =>
          Array.from({ length: 8 }, (_, col) =>
            (row + col) % 2 === 0 ? <rect key={`${row}-${col}`} x={8 + col * 6} y={44 + row * 6} width={6} height={6} /> : null,
          ),
        )}
      </g>
      <path d="M23 6h18l13 50H10z" className="logo-outline" />
      <g className="logo-arm" style={{ transform: `rotate(${beat % 2 ? 18 : -18}deg)` }}>
        <line x1="32" y1="40" x2="32" y2="8" />
        <rect x="27" y="17" width="10" height="7" rx="2" />
      </g>
      <circle cx="32" cy="40" r="3" className="logo-pivot" />
      <rect x="6" y="55" width="52" height="5" rx="2" className="logo-base" />
    </svg>
  );
}
