// The visual builder: make a variant by clicking and dragging instead of typing. It edits
// the same outline the text turns into and writes the rules file after every change, so
// the text and the board follow along, and switching back loses nothing.
import { useEffect, useRef, useState, type PointerEvent as ReactPointerEvent, type ReactNode } from "react";
import {
  REACH,
  atomsOf,
  boardOf,
  covers,
  deletePiece,
  insert,
  newPiece,
  pieceList,
  reletterPiece,
  renamePiece,
  resizeBoard,
  setupOf,
  squareIndex,
  squareName,
  toggle,
  withMoves,
  withSetup,
  type Atom,
  type Cell,
  type Tool,
} from "./variant";
import { Glyph } from "./glyphs";
import { writeRules, type Item, type Mode, type Statement } from "./outline";

type Piece = Extract<Item, { kind: "piece" }>;

interface Props {
  /** The outline to start from, read from the text when the builder opens. */
  start: Item[];
  onChange(text: string): void;
}

export default function Builder({ start, onChange }: Props) {
  const [items, setItems] = useState(start);
  const [current, setCurrent] = useState(0);
  const [pickingGoals, setPickingGoals] = useState(false);
  const update = (next: Item[]) => {
    setItems(next);
    onChange(writeRules(next).text);
  };

  const pieces = pieceList(items);
  const piece = pieces[Math.min(current, pieces.length - 1)];
  const { width, height } = boardOf(items);
  const game = items.find((x) => x.kind === "game");

  const setPiece = (next: Piece) => update(items.map((x) => (x === piece ? next : x)));

  return (
    <div className="builder">
      <Section title="Board" number={1}>
        <div className="row">
          <label className="field grow">
            <span>Name</span>
            <input
              value={game?.kind === "game" ? game.name : ""}
              maxLength={40}
              onChange={(e) => {
                const name = e.target.value.replace(/["\\]/g, "");
                update(
                  game ? items.map((x) => (x === game ? { ...x, name } : x)) : insert(items, { kind: "game", name }),
                );
              }}
            />
          </label>
          <Stepper label="Width" value={width} onChange={(w) => update(resizeBoard(items, w, height))} />
          <Stepper label="Height" value={height} onChange={(h) => update(resizeBoard(items, width, h))} />
        </div>
      </Section>

      <Section title="Pieces" number={2} hint="Pick a piece, then click squares to say where it can go.">
        <div className="piece-tabs" role="tablist">
          {pieces.map((p, i) => (
            <button key={i} role="tab" aria-selected={p === piece} onClick={() => setCurrent(i)} title={p.name}>
              <Glyph piece={p} className="mini-glyph" />
              {p.name}
            </button>
          ))}
          <button
            className="add"
            onClick={() => {
              const made = newPiece(items);
              const last = items.lastIndexOf(pieces[pieces.length - 1]);
              update(last < 0 ? insert(items, made) : [...items.slice(0, last + 1), made, ...items.slice(last + 1)]);
              setCurrent(pieces.length);
            }}
          >
            + New piece
          </button>
        </div>
        {piece && (
          <PieceEditor
            key={pieces.indexOf(piece)}
            piece={piece}
            pieces={pieces}
            height={height}
            onChange={setPiece}
            onRename={(name) => update(renamePiece(items, piece.name, name))}
            onReletter={(symbol) => update(reletterPiece(items, piece.symbol, symbol))}
            onDelete={
              pieces.length > 1
                ? () => {
                    update(deletePiece(items, piece.name));
                    setCurrent(0);
                  }
                : undefined
            }
          />
        )}
      </Section>

      <Section
        title="Setup"
        number={3}
        forceOpen={pickingGoals}
        hint={
          pickingGoals
            ? "Click squares to make them goals. Click Done when you're finished."
            : "Drag pieces onto the board. Drag one off the board to remove it."
        }
      >
        <SetupBoard
          items={items}
          pieces={pieces}
          pickingGoals={pickingGoals}
          onChange={update}
          onDoneGoals={() => setPickingGoals(false)}
        />
      </Section>

      <Section title="Win conditions" number={4}>
        <Rules
          items={items}
          pieces={pieces}
          width={width}
          height={height}
          pickingGoals={pickingGoals}
          onPickGoals={setPickingGoals}
          onChange={update}
        />
      </Section>
    </div>
  );
}

function Section({
  title,
  number,
  hint,
  children,
  forceOpen,
}: {
  forceOpen?: boolean;
  title: string;
  number: number;
  hint?: string;
  children: ReactNode;
}) {
  const [open, setOpen] = useState(number === 2);
  useEffect(() => {
    if (forceOpen) setOpen(true);
  }, [forceOpen]);
  return (
    <section className="b-section">
      <h3>
        <button className="disclosure" aria-expanded={open} onClick={() => setOpen(!open)}>
          {title}
        </button>
      </h3>
      <div hidden={!open}>
        {hint && <p className="hint">{hint}</p>}
        {children}
      </div>
    </section>
  );
}

function Stepper({ label, value, onChange }: { label: string; value: number; onChange(v: number): void }) {
  const set = (v: number) => onChange(Math.max(2, Math.min(16, v)));
  return (
    <div className="field">
      <span>{label}</span>
      <div className="stepper">
        <button aria-label={`Less ${label.toLowerCase()}`} disabled={value <= 2} onClick={() => set(value - 1)}>
          −
        </button>
        <output>{value}</output>
        <button aria-label={`More ${label.toLowerCase()}`} disabled={value >= 16} onClick={() => set(value + 1)}>
          +
        </button>
      </div>
    </div>
  );
}

// One piece: its name and letter, where it moves, and its special lines.

interface PieceProps {
  piece: Piece;
  pieces: Piece[];
  height: number;
  onChange(p: Piece): void;
  onRename(name: string): void;
  onReletter(symbol: string): void;
  onDelete?: () => void;
}

const MODES: { mode: Mode; label: string }[] = [
  { mode: "", label: "Moves and captures" },
  { mode: "quiet", label: "Only moves" },
  { mode: "capture", label: "Only captures" },
];

function describe(a: Atom): string {
  const how =
    a.kind === "leap"
      ? `jump (${a.dx}, ${a.dy})`
      : a.kind === "slide"
        ? `slide ${a.ray}${a.limit ? ` up to ${a.limit}` : ""}`
        : `step ${a.ray}${a.distance > 1 ? ` ${a.distance}` : ""}`;
  const mode = a.mode === "quiet" ? ", not capturing" : a.mode === "capture" ? ", only capturing" : "";
  return how + mode + (a.fromRank ? `, from rank ${a.fromRank}` : "");
}

function PieceEditor({ piece, pieces, height, onChange, onRename, onReletter, onDelete }: PieceProps) {
  const [tool, setTool] = useState<Tool>("jump");
  const [mode, setMode] = useState<Mode>("");
  const [name, setName] = useState(piece.name);
  useEffect(() => setName(piece.name), [piece.name]);
  const atoms = atomsOf(piece.body);
  const others = pieces.filter((p) => p !== piece);

  const nameOk = /^[a-z][a-z0-9_-]*$/.test(name) && !others.some((p) => p.name === name);
  const commitName = () => (nameOk && name !== piece.name ? onRename(name) : setName(piece.name));

  const setBody = (body: Statement[]) => onChange({ ...piece, body });
  const royal = piece.body.some((s) => s.kind === "royal");
  const promote = piece.body.find((s) => s.kind === "promote");

  const cells: ReactNode[] = [];
  for (let dy = REACH; dy >= -REACH; dy--) {
    for (let dx = -REACH; dx <= REACH; dx++) {
      if (dx === 0 && dy === 0) {
        cells.push(
          <div key="home" className="mg home">
            <Glyph piece={piece} className="mini-glyph" />
          </div>,
        );
        continue;
      }
      const hit = atoms.filter((a) => covers(a, dx, dy));
      const modes = new Set(hit.map((a) => a.mode));
      const classes = [
        "mg",
        (dx + dy) % 2 === 0 ? "dark" : "light",
        hit.length > 0 && "on",
        hit.some((a) => a.kind === "slide") && "slide",
        hit.length > 0 && (modes.has("") || modes.size > 1 ? "both" : [...modes][0]),
        hit.length > 0 && hit.every((a) => a.fromRank !== null) && "special",
      ]
        .filter(Boolean)
        .join(" ");
      cells.push(
        <button
          key={`${dx},${dy}`}
          className={classes}
          title={hit.length ? hit.map(describe).join("\n") : undefined}
          aria-label={`${dx} across, ${dy} forward${hit.length ? ": " + hit.map(describe).join(", ") : ""}`}
          onClick={() => setBody(withMoves(piece.body, toggle(atoms, dx, dy, tool, mode)))}
        />,
      );
    }
  }

  return (
    <div className="piece-editor">
      <details className="piece-options">
        <summary>
          Piece settings · {piece.name} ({piece.symbol})
        </summary>
        <div className="row">
          <label className="field grow">
            <span>Name</span>
            <input
              value={name}
              className={nameOk ? undefined : "bad"}
              onChange={(e) => setName(e.target.value.toLowerCase().replace(/\s+/g, "-"))}
              onBlur={commitName}
              onKeyDown={(e) => e.key === "Enter" && commitName()}
            />
          </label>
          <label className="field">
            <span>Letter</span>
            <input
              className="letter-input"
              value={piece.symbol}
              maxLength={1}
              onFocus={(e) => e.target.select()}
              onChange={(e) => {
                const c = e.target.value.slice(-1).toUpperCase();
                if (/^[A-Z]$/.test(c) && !others.some((p) => p.symbol.toUpperCase() === c)) onReletter(c);
              }}
            />
          </label>
          {onDelete && (
            <button className="quiet danger" onClick={onDelete}>
              Delete piece
            </button>
          )}
        </div>
        {!nameOk && (
          <p className="field-note">Use small letters, numbers, and dashes, and a name no other piece has.</p>
        )}

        <label className="check">
          <input
            type="checkbox"
            checked={royal}
            onChange={() =>
              setBody(royal ? piece.body.filter((s) => s.kind !== "royal") : [...piece.body, { kind: "royal" }])
            }
          />
          Royal: can be put in check, like a king
        </label>
        {others.length > 0 && (
          <div className="promote-edit">
            <label className="check">
              <input
                type="checkbox"
                checked={!!promote}
                onChange={() =>
                  setBody(
                    promote
                      ? piece.body.filter((s) => s.kind !== "promote")
                      : [
                          ...piece.body,
                          {
                            kind: "promote",
                            rank: height,
                            to: [others.find((p) => !p.body.some((s) => s.kind === "royal"))?.name ?? others[0].name],
                          },
                        ],
                  )
                }
              />
              Promotes on rank
              {promote && (
                <input
                  type="number"
                  className="small-number"
                  min={1}
                  max={height}
                  value={promote.rank}
                  onChange={(e) => {
                    const rank = Math.max(1, Math.min(height, Number(e.target.value) || 1));
                    setBody(piece.body.map((s) => (s === promote ? { ...promote, rank } : s)));
                  }}
                />
              )}
            </label>
            {promote && (
              <div className="chips" aria-label="Promotes to">
                {others.map((p) => {
                  const on = promote.to.includes(p.name);
                  return (
                    <button
                      key={p.name}
                      className={`chip${on ? " on" : ""}`}
                      aria-pressed={on}
                      disabled={on && promote.to.length === 1}
                      onClick={() =>
                        setBody(
                          piece.body.map((s) =>
                            s === promote
                              ? {
                                  ...promote,
                                  to: on ? promote.to.filter((n) => n !== p.name) : [...promote.to, p.name],
                                }
                              : s,
                          ),
                        )
                      }
                    >
                      {p.name}
                    </button>
                  );
                })}
              </div>
            )}
          </div>
        )}
      </details>
      <div className="move-area">
        <div>
          <div className="move-grid" style={{ gridTemplateColumns: `repeat(${REACH * 2 + 1}, 1fr)` }}>
            {cells}
          </div>
          <p className="forward-note">↑ forward (White's view; Black's pieces move the mirror image)</p>
        </div>
        <div className="move-tools">
          <div className="seg" role="radiogroup" aria-label="Click to add">
            <button role="radio" aria-checked={tool === "jump"} onClick={() => setTool("jump")}>
              Jump
            </button>
            <button role="radio" aria-checked={tool === "slide"} onClick={() => setTool("slide")}>
              Slide
            </button>
          </div>
          <p className="tool-note">
            {tool === "jump"
              ? "Lands right on the square you click, over anything in the way. Jumps reach the same shape in every direction."
              : "Moves along the line up to the square you click, until something blocks it. Click the edge to slide all the way."}
          </p>
          <div className="seg vertical" role="radiogroup" aria-label="Captures">
            {MODES.map((m) => (
              <button key={m.mode} role="radio" aria-checked={mode === m.mode} onClick={() => setMode(m.mode)}>
                <span className={`swatch ${m.mode || "both"}`} />
                {m.label}
              </button>
            ))}
          </div>
        </div>
      </div>
      <pre className="piece-code" aria-label="This piece in the rules file">
        {writeRules([piece]).text.trimEnd()}
      </pre>
    </div>
  );
}

// The starting position, edited by dragging pieces around.

interface SetupProps {
  items: Item[];
  pieces: Piece[];
  pickingGoals: boolean;
  onChange(items: Item[]): void;
  onDoneGoals(): void;
}

type Brush = "move" | "erase" | string;

function SetupBoard({ items, pieces, pickingGoals, onChange, onDoneGoals }: SetupProps) {
  const { width, height } = boardOf(items);
  const cells = setupOf(items);
  const [brush, setBrush] = useState<Brush>("move");
  // A piece being carried: what it is, the square it came from (null from the palette),
  // and where the pointer is.
  const [carry, setCarry] = useState<{
    piece: string;
    from: number | null;
    x: number;
    y: number;
    moved: boolean;
  } | null>(null);
  // A stroke of painting with a brush: what it puts down, and the squares done so far.
  const stroke = useRef<{ put: Cell; done: Set<number> } | null>(null);
  const latest = useRef({ items, cells });
  latest.current = { items, cells };

  const reaching = items.find((x) => x.kind === "winReaching");
  const goals = new Set(
    reaching?.kind === "winReaching"
      ? reaching.squares.map((s) => squareIndex(s, width)).filter((i) => i !== null)
      : [],
  );

  const squareAt = (x: number, y: number): number | null => {
    const el = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-setup-sq]");
    return el ? Number(el.dataset.setupSq) : null;
  };

  const put = (sq: number, value: Cell) => {
    const { items, cells } = latest.current;
    if (cells[sq] === value) return;
    const next = [...cells];
    next[sq] = value;
    onChange(withSetup(items, next));
  };

  // Listens on the whole window, so a drag carries on wherever the pointer goes.
  useEffect(() => {
    const move = (e: PointerEvent) => {
      if (carry) {
        const moved = carry.moved || carry.from === null || Math.hypot(e.clientX - carry.x, e.clientY - carry.y) > 4;
        setCarry({ ...carry, x: e.clientX, y: e.clientY, moved });
      }
      const s = stroke.current;
      if (!s) return;
      const sq = squareAt(e.clientX, e.clientY);
      if (sq !== null && !s.done.has(sq)) {
        s.done.add(sq);
        put(sq, s.put);
      }
    };
    const up = (e: PointerEvent) => {
      stroke.current = null;
      if (!carry) return;
      setCarry(null);
      const to = squareAt(e.clientX, e.clientY);
      const { items, cells } = latest.current;
      const next = [...cells];
      if (carry.from !== null) {
        if (!carry.moved || to === carry.from) return;
        next[carry.from] = null;
      }
      if (to !== null) next[to] = carry.piece;
      onChange(withSetup(items, next));
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    window.addEventListener("pointercancel", up);
    return () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      window.removeEventListener("pointercancel", up);
    };
  });

  const down = (e: ReactPointerEvent, sq: number) => {
    if (e.button !== 0) return;
    e.preventDefault();
    if (pickingGoals) {
      if (reaching?.kind !== "winReaching") return;
      const name = squareName(sq, width);
      const squares = goals.has(sq) ? reaching.squares.filter((s) => s !== name) : [...reaching.squares, name];
      onChange(items.map((x) => (x === reaching ? { ...reaching, squares } : x)));
      return;
    }
    if (brush === "move") {
      const c = cells[sq];
      if (c) setCarry({ piece: c, from: sq, x: e.clientX, y: e.clientY, moved: false });
      return;
    }
    const value = brush === "erase" || cells[sq] === brush ? null : brush;
    stroke.current = { put: value, done: new Set([sq]) };
    put(sq, value);
  };

  /** Replaces Black's pieces with White's, mirrored onto Black's side. */
  const mirror = () => {
    const next = cells.map((c) => (c && c !== c.toUpperCase() ? null : c));
    cells.forEach((c, sq) => {
      const other = (height - 1 - Math.floor(sq / width)) * width + (sq % width);
      if (c && c === c.toUpperCase() && !next[other]) next[other] = c.toLowerCase();
    });
    onChange(withSetup(items, next));
  };

  const palette = (side: "white" | "black") =>
    pieces.map((p) => {
      const letter = side === "white" ? p.symbol.toUpperCase() : p.symbol.toLowerCase();
      return (
        <button
          key={side + p.name}
          className={`pal${brush === letter ? " on" : ""}`}
          title={`${side} ${p.name}: click to paint squares, or drag onto the board`}
          aria-pressed={brush === letter}
          onPointerDown={(e) => {
            if (e.button !== 0) return;
            setBrush(letter);
            setCarry({ piece: letter, from: null, x: e.clientX, y: e.clientY, moved: false });
          }}
        >
          <Glyph piece={p} side={side} />
        </button>
      );
    });

  const rows = Array.from({ length: height }, (_, i) => height - 1 - i);
  return (
    <div className="setup">
      <div
        className="setup-board"
        style={{ gridTemplateColumns: `repeat(${width}, 1fr)`, aspectRatio: `${width} / ${height}` }}
      >
        {rows.map((rank) =>
          Array.from({ length: width }, (_, file) => {
            const sq = rank * width + file;
            const c = cells[sq];
            const piece = c && pieces.find((p) => p.symbol.toUpperCase() === c.toUpperCase());
            const lifted = carry?.moved && carry.from === sq;
            return (
              <div
                key={sq}
                data-setup-sq={sq}
                className={`ssq ${(rank + file) % 2 === 0 ? "dark" : "light"}${goals.has(sq) ? " goal" : ""}${pickingGoals ? " picking" : ""}`}
                onPointerDown={(e) => down(e, sq)}
                title={squareName(sq, width)}
              >
                {piece && !lifted && <Glyph piece={piece} side={c === c.toUpperCase() ? "white" : "black"} />}
              </div>
            );
          }),
        )}
      </div>
      <div className="setup-tools">
        {pickingGoals ? (
          <button className="primary" onClick={onDoneGoals}>
            Done picking goals
          </button>
        ) : (
          <>
            <div className="seg">
              <button
                aria-pressed={brush === "move"}
                className={brush === "move" ? "on" : ""}
                onClick={() => setBrush("move")}
              >
                Move
              </button>
              <button
                aria-pressed={brush === "erase"}
                className={brush === "erase" ? "on" : ""}
                onClick={() => setBrush("erase")}
              >
                Erase
              </button>
            </div>
            <div className="palette" aria-label="White pieces">
              {palette("white")}
            </div>
            <div className="palette" aria-label="Black pieces">
              {palette("black")}
            </div>
            <div className="row tight">
              <button className="quiet" onClick={mirror} title="Copy White's pieces to Black's side, mirrored">
                Copy White to Black
              </button>
              <button
                className="quiet"
                onClick={() =>
                  onChange(
                    withSetup(
                      items,
                      cells.map(() => null),
                    ),
                  )
                }
              >
                Clear
              </button>
            </div>
          </>
        )}
      </div>
      {carry?.moved && (
        <div className="ghost" style={{ left: carry.x, top: carry.y, width: 44, height: 44 }} aria-hidden>
          <Glyph
            piece={
              pieces.find((p) => p.symbol.toUpperCase() === carry.piece.toUpperCase()) ?? {
                name: "",
                symbol: carry.piece,
              }
            }
            side={carry.piece === carry.piece.toUpperCase() ? "white" : "black"}
          />
        </div>
      )}
    </div>
  );
}

// Special rules and ways to win, as switches.

interface RulesProps {
  items: Item[];
  pieces: Piece[];
  width: number;
  height: number;
  pickingGoals: boolean;
  onPickGoals(on: boolean): void;
  onChange(items: Item[]): void;
}

function Rules({ items, pieces, width, height, pickingGoals, onPickGoals, onChange }: RulesProps) {
  // Castling lines switched off are kept here, so switching back on restores them.
  const savedCastles = useRef<Item[]>([]);
  const find = <K extends Item["kind"]>(kind: K, test: (x: Extract<Item, { kind: K }>) => boolean = () => true) =>
    items.find((x): x is Extract<Item, { kind: K }> => x.kind === kind && test(x as Extract<Item, { kind: K }>));
  const toggleItem = (existing: Item | undefined, make: () => Item) =>
    onChange(existing ? items.filter((x) => x !== existing) : insert(items, make()));
  const edit = <T extends Item>(item: T, change: Partial<T>) =>
    onChange(items.map((x) => (x === item ? { ...item, ...change } : x)));

  const enPassant = find("rule", (x) => x.rule === "en-passant");
  const forced = find("rule", (x) => x.rule === "forced-captures");
  const explosions = find("explosions");
  const castles = items.filter((x) => x.kind === "castle");
  const checkmate = find("win", (x) => x.by === "checkmate");
  const noMoves = find("win", (x) => x.by === "no-moves");
  const capturing = find("winCapturing");
  const reaching = find("winReaching");
  const draw = find("draw", (x) => x.by === "stalemate");
  const repetition = find("draw", (x) => x.by === "repetition");
  const fifty = find("draw", (x) => x.by === "fifty-moves");
  const royal = pieces.find((p) => p.body.some((s) => s.kind === "royal")) ?? pieces[0];
  const centre = () => {
    const files = width % 2 ? [Math.floor(width / 2)] : [width / 2 - 1, width / 2];
    const ranks = height % 2 ? [Math.floor(height / 2)] : [height / 2 - 1, height / 2];
    return ranks.flatMap((r) => files.map((f) => squareName(r * width + f, width)));
  };

  const pick = (value: string, set: (name: string) => void) => (
    <select value={value} onChange={(e) => set(e.target.value)}>
      {pieces.map((p) => (
        <option key={p.name} value={p.name}>
          {p.name}
        </option>
      ))}
    </select>
  );

  return (
    <div className="rules">
      <div className="rule-group">
        <h4>Special rules</h4>
        <Switch on={!!enPassant} onChange={() => toggleItem(enPassant, () => ({ kind: "rule", rule: "en-passant" }))}>
          En passant: pieces that step two squares forward can be captured in passing
        </Switch>
        <Switch on={!!forced} onChange={() => toggleItem(forced, () => ({ kind: "rule", rule: "forced-captures" }))}>
          Forced captures: if you can capture, you must
        </Switch>
        <Switch
          on={!!explosions}
          onChange={() => toggleItem(explosions, () => ({ kind: "explosions", radius: 1, spare: [] }))}
        >
          Explosions: every capture blows up the pieces around it
        </Switch>
        {explosions && (
          <div className="sub">
            <label className="inline">
              Blast reaches
              <input
                type="number"
                className="small-number"
                min={1}
                max={3}
                value={explosions.radius ?? 1}
                onChange={(e) => edit(explosions, { radius: Math.max(1, Math.min(3, Number(e.target.value) || 1)) })}
              />
              squares. Safe from blasts:
            </label>
            <div className="chips">
              {pieces.map((p) => {
                const on = explosions.spare.includes(p.name);
                return (
                  <button
                    key={p.name}
                    className={`chip${on ? " on" : ""}`}
                    aria-pressed={on}
                    onClick={() =>
                      edit(explosions, {
                        spare: on ? explosions.spare.filter((n) => n !== p.name) : [...explosions.spare, p.name],
                      })
                    }
                  >
                    {p.name}
                  </button>
                );
              })}
            </div>
          </div>
        )}
        {(castles.length > 0 || savedCastles.current.length > 0) && (
          <Switch
            on={castles.length > 0}
            onChange={() => {
              if (castles.length) {
                savedCastles.current = castles;
                onChange(items.filter((x) => x.kind !== "castle"));
              } else onChange(savedCastles.current.reduce(insert, items));
            }}
          >
            Castling (
            {(castles.length ? castles : savedCastles.current)
              .map((c) => (c.kind === "castle" ? c.name : ""))
              .join(" and ")}
            )
          </Switch>
        )}
      </div>

      <div className="rule-group">
        <h4>How the game ends</h4>
        <Switch on={!!checkmate} onChange={() => toggleItem(checkmate, () => ({ kind: "win", by: "checkmate" }))}>
          Checkmate the royal piece
        </Switch>
        <Switch
          on={!!capturing}
          onChange={() => toggleItem(capturing, () => ({ kind: "winCapturing", piece: royal.name }))}
        >
          Capture the {capturing ? pick(capturing.piece, (piece) => edit(capturing, { piece })) : "…"}
        </Switch>
        <Switch
          on={!!reaching}
          onChange={() => {
            if (reaching) onPickGoals(false);
            toggleItem(reaching, () => ({ kind: "winReaching", squares: centre(), piece: royal.name }));
          }}
        >
          Get the {reaching ? pick(reaching.piece, (piece) => edit(reaching, { piece })) : "…"} to a goal square
        </Switch>
        {reaching && (
          <div className="sub">
            <span className="goal-list">{reaching.squares.join(", ") || "No goal squares yet"}</span>
            <button className="quiet" onClick={() => onPickGoals(!pickingGoals)}>
              {pickingGoals ? "Done" : "Pick goal squares on the board"}
            </button>
          </div>
        )}
        <Switch on={!!noMoves} onChange={() => toggleItem(noMoves, () => ({ kind: "win", by: "no-moves" }))}>
          Win by running out of moves (or losing every piece)
        </Switch>
        <Switch on={!!draw} onChange={() => toggleItem(draw, () => ({ kind: "draw", by: "stalemate" }))}>
          No moves while not in check is a draw (stalemate)
        </Switch>
        <Switch on={!!repetition} onChange={() => toggleItem(repetition, () => ({ kind: "draw", by: "repetition" }))}>
          The same position three times is a draw
        </Switch>
        <Switch on={!!fifty} onChange={() => toggleItem(fifty, () => ({ kind: "draw", by: "fifty-moves" }))}>
          Fifty moves each without a capture or a pawn-like (promoting) piece moving is a draw
        </Switch>
      </div>
    </div>
  );
}

function Switch({ on, onChange, children }: { on: boolean; onChange(): void; children: ReactNode }) {
  return (
    <div className={`switch-row${on ? " on" : ""}`}>
      <button role="switch" aria-checked={on} className="switch" onClick={onChange}>
        <span />
      </button>
      <div className="switch-label" onClick={(e) => (e.target as HTMLElement).closest("select") || onChange()}>
        {children}
      </div>
    </div>
  );
}
