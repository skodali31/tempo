// The hand changes direction on each move.
export function Logo({ beat = 0, size = 44 }: { beat?: number; size?: number }) {
  return (
    <span aria-hidden className="dial" style={{ width: size, height: size }}>
      <span style={{ transform: `rotate(${beat % 2 ? -33 : 33}deg)` }} />
    </span>
  );
}
