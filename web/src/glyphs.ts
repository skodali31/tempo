// How pieces are drawn. Chess symbols get chess glyphs (with U+FE0E so they never turn
// into emoji); any other piece shows its letter.
const GLYPHS: Record<string, string> = {
  K: "♚",
  Q: "♛",
  R: "♜",
  B: "♝",
  N: "♞",
  P: "♟",
};

export const glyph = (symbol: string) => {
  const g = GLYPHS[symbol.toUpperCase()];
  return g ? g + "︎" : symbol.toUpperCase();
};

/** Whether a piece is drawn as a letter rather than a chess glyph. */
export const lettered = (symbol: string) => !GLYPHS[symbol.toUpperCase()];
