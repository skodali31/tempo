import type { ReactNode } from "react";

/** The stand every picture sits on. */
const BASE = "M10 40h25a2 2 0 0 0 0-4H10a2 2 0 0 0 0 4z";

/** Pictures on a 45 by 45 grid: `body` is filled, `lines` are drawn on top of it. */
type Drawing = { body: string[]; lines?: string[]; dots?: [number, number, number][] };

const CLASSIC: Record<string, Drawing> = {
  P: {
    body: ["M11 39v-3q6-4 8-13l-2-2h11l-2 2q2 9 8 13v3Z", "M22.5 8a6.8 6.8 0 1 1 0 13.6 6.8 6.8 0 1 1 0-13.6Z"],
    lines: ["M13 35h19"],
  },
  R: {
    body: ["M8 39v-4l4-4 1-13-4-4V6h6v5h5V6h5v5h5V6h6v8l-4 4 1 13 4 4v4Z"],
    lines: ["M11 15h23M14 19h17M13 31h19M10 35h25"],
  },
  B: {
    body: ["M8 39v-3l8-5v-4C4 17 19 13 22.5 5L26 10l-6 10 8-8q10 8 1 15v4l8 5v3Z"],
    lines: ["M17 27h11M17 31h11M11 35h23"],
  },
  N: {
    body: ["M8 39v-4q2-5 9-8 6-3 6-9l-4 3-6 1-4 4-4-4 8-11 5-2V4l6 4C36 9 39 23 36 35v4Z"],
    lines: ["M25 12q11 5 7 19M10 35h24"],
    dots: [[15.5,14,1.25],[9,21,.8]],
  },
  Q: {
    body: ["M8 39v-4l4-4L6 12l10 10-2-14 8.5 13L31 8l-2 14 10-10-6 19 4 4v4Z",
      ...[[6,12],[14,8],[31,8],[39,12]].map(([x,y]) => `M${x} ${y-2}a2 2 0 1 1 0 4 2 2 0 1 1 0-4`)],
    lines: ["M12 28q10-3 21 0M13 31h19M10 35h25"],
  },
  K: {
    body: ["M21 14v-4h-4V7h4V3h3v4h4v3h-4v4C37 7 45 18 33 29v3l4 3v4H8v-4l4-3v-3C0 18 8 7 21 14Z"],
    lines: ["M22.5 15v9M12 28q10-4 21 0M13 32q10-3 19 0M10 35h25"],
  },
};

const PICTURES: Record<string, Drawing> = {
  // A horse's head with stripes down the neck.
  zebra: {
    body: [
      BASE,
      "M23 10l2-5 2.5 5.5c6 2 10 9 10 17V36H15c0-5 3-7.5 6-9.5-3-1.2-6.3.2-9.3 2.3-2.2 1.4-4.6.2-4.6-2 0-2 1.6-3.8 3.6-5.8l6.3-7c1.2-2.7 3.6-4 6-4z",
    ],
    lines: ["M31 14l-4.5 5", "M34 19l-6 6", "M36 25l-6.5 6", "M36.5 31L32 35", "M22 15.5l2.5 3"],
    dots: [[19, 15.5, 1.3]],
  },
  // A two-humped camel standing side on.
  camel: {
    body: [
      BASE,
      "M8.5 28c0-4 1-6 3.5-7 1-6 3-8 4.5-8 1.5 0 3.5 2 4.5 7 1-5 3-7 4.5-7 1.5 0 3.5 2 4.5 8h3c1-4 1-8 2-10l4-.5c1.5 0 2 1.5 2 3l-3.5 1.5c-.5 4-.5 9-2.5 12l-1 1V36h-3.5v-7H17v7h-3.5v-7c-2.5 0-5 0-5-1z",
    ],
    lines: ["M17 23c2 1 6 1 8 0"],
    dots: [[38, 12.6, 0.9]],
  },
  // A lance with a pennant, on a round stand.
  lancer: {
    body: [
      BASE,
      "M13 36c0-4 4-6.5 9.5-6.5S32 32 32 36z",
      "M21 30V13h3v17z",
      "M22.5 3.5l5 9.5h-10z",
      "M24 14l12 4-12 4z",
    ],
    lines: ["M16.5 33.5h12"],
  },
  // A frog, ready to hop.
  skipper: {
    body: [
      BASE,
      "M9.5 36c0-8.5 5.5-14 13-14s13 5.5 13 14z",
      "M16 23.5a4.5 4.5 0 1 1 .01 0z",
      "M29 23.5a4.5 4.5 0 1 1 .01 0z",
    ],
    lines: ["M17 29.5q5.5 3.5 11 0", "M12.5 36c1-2.5 3.5-3.5 5.5-2", "M32.5 36c-1-2.5-3.5-3.5-5.5-2"],
    dots: [
      [16, 19.5, 1.6],
      [29, 19.5, 1.6],
    ],
  },
  // A tower with a key on it: it keeps the gate.
  warden: {
    body: [BASE, "M12 36v-3l2.5-2.5V17L12 14.5V8h4.5v3.5h3V8h6v3.5h3V8H33v6.5L30.5 17v13.5L33 33v3z"],
    lines: [
      "M22.5 22.5V31",
      "M22.5 27.5h2.8",
      "M22.5 30.5h2.8",
      "M22.5 22.5a2.8 2.8 0 1 1 .01 0z",
      "M14.5 17h16",
      "M14.5 30.5h16",
    ],
  },
};

type Shown = { name: string; symbol: string };

/** Whether a piece is drawn as a picture, a chess glyph, or its letter. */
export function kindOf(piece: Shown): "picture" | "glyph" | "letter" {
  if (PICTURES[piece.name.toLowerCase()]) return "picture";
  return CLASSIC[piece.symbol.toUpperCase()] ? "glyph" : "letter";
}

function face(piece: Shown): ReactNode {
  const picture = PICTURES[piece.name.toLowerCase()] ?? CLASSIC[piece.symbol.toUpperCase()];
  if (picture) {
    return (
      <svg viewBox="0 0 45 45" aria-hidden>
        {picture.body.map((d, i) => (
          <path key={i} className="body" d={d} />
        ))}
        {picture.lines?.map((d, i) => (
          <path key={i} className="line" d={d} />
        ))}
        {picture.dots?.map(([cx, cy, r], i) => (
          <circle key={i} className="dot" cx={cx} cy={cy} r={r} />
        ))}
      </svg>
    );
  }
  return piece.symbol.toUpperCase();
}

/**
 * A piece as it's drawn: `className` is "piece" on the board or "mini-glyph" in lists,
 * and `side` colours it (lists leave it out and use the text colour).
 */
export function Glyph({
  piece,
  side,
  className = "piece",
}: {
  piece: Shown;
  side?: "white" | "black";
  className?: string;
}) {
  const kind = kindOf(piece);
  const classes = [className, side, kind !== "glyph" ? kind : "facet"].filter(Boolean).join(" ");
  return <span className={classes}>{face(piece)}</span>;
}
