// A rules file as an outline: one entry per line, the shape `outline()` in
// crates/web/src/outline.rs produces. The visual builder edits an outline and
// `writeRules` turns that into text, which is what the board is built from.

export type Mode = "" | "quiet" | "capture";

export type Statement = { id?: string } & (
  | { kind: "comment"; text: string }
  | { kind: "step"; dirs: string[]; distance: number | null; mode: Mode; fromRank: number | null }
  | { kind: "slide"; dirs: string[]; limit: number | null; mode: Mode; fromRank: number | null }
  | { kind: "leap"; dx: number; dy: number; mode: Mode; fromRank: number | null }
  | { kind: "royal" }
  | { kind: "promote"; rank: number; to: string[] }
);

export type Item = { id?: string } & (
  | { kind: "comment"; text: string }
  | { kind: "game"; name: string }
  | { kind: "board"; width: number; height: number }
  | { kind: "piece"; name: string; symbol: string; body: Statement[] }
  | { kind: "setup"; text: string }
  | { kind: "castle"; name: string; kingFrom: string; kingTo: string; rookFrom: string; rookTo: string }
  | { kind: "rule"; rule: "en-passant" | "forced-captures" }
  | { kind: "explosions"; radius: number | null; spare: string[] }
  | { kind: "win"; by: "checkmate" | "no-moves" }
  | { kind: "winCapturing"; piece: string }
  | { kind: "winReaching"; squares: string[]; piece: string }
  | { kind: "draw"; by: "stalemate" | "repetition" | "fifty-moves" }
);

export const DIRECTIONS = [
  "orthogonal",
  "diagonal",
  "all",
  "forward",
  "backward",
  "sideways",
  "forward-diagonal",
  "backward-diagonal",
];

function statement(s: Statement): string {
  const extras = (mode: Mode, fromRank: number | null) =>
    (mode ? ` ${mode}` : "") + (fromRank !== null ? ` from rank ${fromRank}` : "");
  switch (s.kind) {
    case "comment":
      return `# ${s.text}`.trimEnd();
    case "step":
      return `step ${s.dirs.join(" ")}${s.distance !== null ? ` ${s.distance}` : ""}${extras(s.mode, s.fromRank)}`;
    case "slide":
      return `slide ${s.dirs.join(" ")}${s.limit !== null ? ` up to ${s.limit}` : ""}${extras(s.mode, s.fromRank)}`;
    case "leap":
      return `leap (${s.dx}, ${s.dy})${extras(s.mode, s.fromRank)}`;
    case "royal":
      return "royal";
    case "promote":
      return `promote on rank ${s.rank} to ${s.to.join(" ")}`;
  }
}

/** Which group an item belongs to; a blank line goes between groups. */
function group(item: Item): string {
  switch (item.kind) {
    case "game":
    case "board":
      return "header";
    case "rule":
    case "explosions":
      return "rule";
    case "win":
    case "winCapturing":
    case "winReaching":
    case "draw":
      return "end";
    default:
      return item.kind;
  }
}

function line(item: Exclude<Item, { kind: "piece" }>): string {
  switch (item.kind) {
    case "comment":
      return `# ${item.text}`.trimEnd();
    case "game":
      return `game "${item.name}"`;
    case "board":
      return `board ${item.width} by ${item.height}`;
    case "setup":
      return `setup "${item.text}"`;
    case "castle":
      return `castle ${item.name} king ${item.kingFrom} ${item.kingTo} rook ${item.rookFrom} ${item.rookTo}`;
    case "rule":
      return `rule ${item.rule}`;
    case "explosions":
      return (
        "rule explosions" +
        (item.radius !== null ? ` radius ${item.radius}` : "") +
        (item.spare.length ? ` spare ${item.spare.join(" ")}` : "")
      );
    case "win":
      return `win by ${item.by}`;
    case "winCapturing":
      return `win by capturing ${item.piece}`;
    case "winReaching":
      return `win by reaching ${item.squares.join(" ")} with ${item.piece}`;
    case "draw":
      return `draw by ${item.by}`;
  }
}

/**
 * Writes an outline as a rules file. `owners[i]` is the id of the item or statement that
 * wrote line `i + 1`, so a problem on a line can be traced to its part.
 */
export function writeRules(items: Item[]): { text: string; owners: (string | undefined)[] } {
  const lines: string[] = [];
  const owners: (string | undefined)[] = [];
  const push = (text: string, owner?: string) => {
    lines.push(text);
    owners.push(owner);
  };
  // A piece with one move and no comments fits on one line.
  const short = (p: Extract<Item, { kind: "piece" }>) =>
    p.body.length <= 1 && p.body.every((s) => s.kind !== "comment");

  let previous: Item | null = null;
  items.forEach((item, i) => {
    // Comments belong to the item after them, so they take that item's place.
    const anchor = items.slice(i).find((x) => x.kind !== "comment") ?? item;
    if (previous) {
      const same = group(previous) === group(anchor);
      const tall = (x: Item) => x.kind === "piece" && !short(x);
      // The notes at the top of a file stand apart from what follows them.
      const opening = previous.kind === "comment" && item.kind !== "comment" && items.slice(0, i).every((x) => x.kind === "comment");
      if (opening || (previous.kind !== "comment" && (!same || tall(previous) || tall(anchor)))) push("");
    }
    if (item.kind === "piece") {
      const head = `piece ${item.name} ${item.symbol}`;
      if (short(item)) {
        const inside = item.body.map((s) => ` ${statement(s)} `).join("") || " ";
        push(`${head} {${inside}}`, item.body[0]?.id ?? item.id);
      } else {
        push(`${head} {`, item.id);
        for (const s of item.body) push(`  ${statement(s)}`, s.id);
        push("}", item.id);
      }
    } else {
      push(line(item), item.id);
    }
    previous = item;
  });
  return { text: lines.join("\n") + "\n", owners };
}
