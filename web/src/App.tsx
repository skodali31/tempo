import { Library } from "./Library";
import { useEffect, useRef, useState } from "react";
import { Board, type Ending } from "./Board";
import Builder from "./Builder";
import { Editor, type EditorHandle } from "./Editor";
import { LEVELS, think } from "./engine";
import { EXAMPLES } from "./examples";
import { Install } from "./Install";
import { Logo } from "./Logo";
import { forcedNote } from "./forced";
import { Material } from "./Material";
import type { Item } from "./outline";
import { shareLink, unpackRules } from "./share";
import { compile, outlineOf, stateOf, type Game, type Problem, type State } from "./tempo";

const REPO = "https://github.com/skodali31/tempo";

const SAVED = "tempo-playground-source";

type Side = "white" | "black";

/** What the end screen says: a headline, then who won or why it's a draw. */
function endingOf(outcome: NonNullable<State["outcome"]>, computer: Side | null): Ending {
  const { winner, reason, text } = outcome;
  const sentence = (s: string) => s.charAt(0).toUpperCase() + s.slice(1) + ".";
  if (!winner) {
    const why = text.replace(/^Draw: /, "");
    return { title: reason === "stalemate" ? "Stalemate" : "Draw", detail: sentence(why), loser: null };
  }
  const loser = winner === "white" ? "black" : "white";
  const wins = computer ? (winner === computer ? "The computer wins" : "You win") : `${winner === "white" ? "White" : "Black"} wins`;
  if (reason === "checkmate") return { title: "Checkmate", detail: `${wins}.`, loser };
  const how = text.replace(/^(White|Black) wins /, "");
  return { title: computer ? (winner === computer ? "You lose" : "You win") : wins, detail: sentence(how), loser };
}

function load(): string {
  try {
    return localStorage.getItem(SAVED) ?? EXAMPLES[0].source;
  } catch {
    return EXAMPLES[0].source;
  }
}

const HINTS = "tempo.forced-hints";

/** Whether to point out forced moves; on unless the player turned it off. */
function loadHints(): boolean {
  try {
    return localStorage.getItem(HINTS) !== "off";
  } catch {
    return true;
  }
}

function saveHints(on: boolean) {
  try {
    localStorage.setItem(HINTS, on ? "on" : "off");
  } catch {
    // As above.
  }
}

function save(source: string) {
  try {
    localStorage.setItem(SAVED, source);
  } catch {
    // Private windows may refuse; the page works the same without it.
  }
}

export function App() {
  const [source, setSource] = useState(load);
  const [problems, setProblems] = useState<Problem[]>([]);
  const [state, setState] = useState<State | null>(null);
  // How long the last compile took; null until the first one.
  const [ms, setMs] = useState<number | null>(null);
  const [flipped, setFlipped] = useState(false);
  const [perft, setPerft] = useState<string | null>(null);
  const game = useRef<Game | null>(null);
  // The rules the current game was built from, for the engine worker to build its own.
  const compiled = useRef("");
  const editor = useRef<EditorHandle>(null);
  // The builder, when it's open: the outline it started from, and a number that changes
  // whenever it must start over from new text.
  const [builder, setBuilder] = useState<{ start: Item[]; key: number } | null>(null);
  const [cantSwitch, setCantSwitch] = useState(false);
  // Every move flips the logo's pendulum.
  const [beat, setBeat] = useState(0);
  // The side the computer plays, if any, and how hard it tries.
  const [computer, setComputer] = useState<Side | null>(null);
  const [level, setLevel] = useState(1);
  // A line about the last share link: copied, or couldn't be read.
  const [hints, setHints] = useState(loadHints);
  const [shareNote, setShareNote] = useState<string | null>(null);

  const openBuilder = (text: string) => {
    const result = outlineOf(text);
    setCantSwitch(!result.ok);
    if (result.ok) setBuilder({ start: result.items, key: Date.now() });
  };

  // Recompile shortly after each edit. The moves played so far are replayed on the new
  // game for as long as they're still legal, so a rule can be changed mid-game.
  useEffect(() => {
    const timer = setTimeout(() => {
      save(source);
      // A share link left in the address bar no longer matches once the rules change.
      if (location.hash.startsWith("#rules=")) window.history.replaceState(null, "", location.pathname + location.search);
      const result = compile(source);
      setMs(result.ms);
      if (!result.ok) {
        setProblems(result.problems);
        return;
      }
      const history = game.current ? stateOf(game.current).history : [];
      game.current?.free();
      game.current = result.game;
      compiled.current = source;
      for (const m of history) if (!result.game.play(m)) break;
      setProblems([]);
      setPerft(null);
      setState(stateOf(result.game));
    }, 150);
    return () => clearTimeout(timer);
  }, [source]);

  // A share link opens with its rules, as a new game. The rules then leave the address,
  // so reloading keeps your edits rather than going back to the link's version.
  useEffect(() => {
    const open = async () => {
      let shared: string | null;
      try {
        shared = await unpackRules(location.hash);
      } catch {
        setShareNote("The rules in this link couldn't be read. It may have been cut short when it was copied.");
        return;
      }
      if (shared === null) return;
      window.history.replaceState(null, "", location.pathname + location.search);
      game.current?.free();
      game.current = null;
      setComputer(null);
      setFlipped(false);
      setSource(shared);
      setBuilder((b) => {
        if (!b) return b;
        const result = outlineOf(shared);
        return result.ok ? { start: result.items, key: Date.now() } : null;
      });
      setShareNote(null);
    };
    open();
    window.addEventListener("hashchange", open);
    return () => window.removeEventListener("hashchange", open);
  }, []);

  const share = async () => {
    const link = await shareLink(source, location.href);
    try {
      await navigator.clipboard.writeText(link);
      setShareNote("Link copied. Anyone who opens it gets these rules.");
    } catch {
      // Without clipboard access, the address bar holds the link to copy by hand.
      window.history.replaceState(null, "", link);
      setShareNote("Copy the link from the address bar. Anyone who opens it gets these rules.");
    }
  };

  useEffect(() => {
    if (!shareNote) return;
    const timer = setTimeout(() => setShareNote(null), 8000);
    return () => clearTimeout(timer);
  }, [shareNote]);

  const update = () => {
    if (game.current) setState(stateOf(game.current));
    setPerft(null);
    setBeat((b) => b + 1);
  };

  const computerTurn = !!state && !state.outcome && !problems.length && computer === state.turn;

  // When it's the computer's turn, it picks a move after a short pause, so the board
  // shows your move before the search starts. If anything changes while it thinks (a
  // take-back, an edit to the rules), its answer is thrown away.
  useEffect(() => {
    if (!computerTurn || !state) return;
    let cancelled = false;
    const timer = setTimeout(async () => {
      const m = await think(compiled.current, state.history, level);
      const g = game.current;
      if (cancelled || !m || !g) return;
      if (stateOf(g).history.length !== state.history.length) return;
      g.play(m);
      update();
    }, 250);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [computerTurn, state, level]);

  // Taking back against the computer undoes its reply too, so it's your move again.
  const takeBack = () => {
    const g = game.current;
    if (!g) return;
    g.undo();
    if (computer && stateOf(g).turn === computer) g.undo();
    update();
  };

  const chooseOpponent = (value: string) => {
    const side = value === "white" || value === "black" ? value : null;
    setComputer(side);
    // You play from the bottom of the board.
    setFlipped(side === "white");
  };

  const countMoves = () => {
    if (!game.current) return;
    const lines: string[] = [];
    for (let depth = 1; depth <= 4; depth++) {
      const start = performance.now();
      const n = game.current.perft(depth);
      const t = performance.now() - start;
      lines.push(`${depth}: ${n.toLocaleString()} (${t.toFixed(0)} ms)`);
      if (t > 1500) break;
    }
    setPerft(lines.join("\n"));
  };

  const stale = problems.length > 0;
  // The player at the top of the board, and at the bottom, with what to call them.
  const top: Side = flipped ? "white" : "black";
  const bottom: Side = flipped ? "black" : "white";
  const who = (side: Side) =>
    computer ? (side === computer ? "Computer" : "You") : side === "white" ? "White" : "Black";
  // A line under the board when the rules leave the player to move only a few moves.
  const mover = state && who(state.turn);
  const note = state && !stale && hints ? forcedNote(state, mover === "Computer" ? "The computer" : mover!) : null;
  const ending = state?.outcome ? endingOf(state.outcome, computer) : null;
  const status = !state
    ? ""
    : state.outcome
      ? state.outcome.text
      : computerTurn
        ? `The computer is thinking${state.check ? " (in check)" : ""}…`
        : `${state.turn === "white" ? "White" : "Black"} to move${state.check ? ", in check" : ""}`;

  const loadGame = (name: string) => {
    const ex = EXAMPLES.find((x) => x.name === name);
    if (ex) openRules(ex.source);
  };

  const openRules = (text: string) => {
    if (text === source) {
      game.current?.reset();
      update();
      return;
    }
    // A different game starts from its first move.
    game.current?.free();
    game.current = null;
    setSource(text);
    if (builder) openBuilder(text);
  };

  return (
    <div className="app">
      <a className="skip" href="#board-card">
        Skip to the board
      </a>
      <header className="top">
        <div className="top-inner">
        <a className="brand" href={REPO} aria-label="Tempo on GitHub">
          <Logo beat={beat} />
          <span className="wordmark">tempo</span>
        </a>
        <Library source={source} onOpen={openRules} notify={setShareNote}
          onRename={text => {
            setSource(text);
            if (builder) openBuilder(text);
          }} />
        <nav>
          <label className="start-from">
            <span className="start-label">Start from</span>
            <select aria-label="Start from" value={EXAMPLES.find(ex => ex.source === source)?.name ?? ""} onChange={(e) => loadGame(e.target.value)}>
              <option value="">Examples…</option>
              {EXAMPLES.map((ex) => (
                <option key={ex.name}>{ex.name}</option>
              ))}
            </select>
          </label>
          <Install onNote={setShareNote} />
          <button className="btn prominent" onClick={share} title="Copy a link that opens these rules">
            Share
          </button>
          <a className="wide-only" href={`${REPO}/blob/main/docs/language.md`}>
            Guide
          </a>
          <a className="wide-only" href={REPO}>
            GitHub
          </a>
        </nav>
        </div>
      </header>
      {/* Notes float over the page rather than pushing it down. The region is always
          there so screen readers announce what appears in it. */}
      <div className="toast-region" role="status">
        {shareNote && (
          <p className="share-note" key={shareNote}>
            <span>{shareNote}</span>
            <button className="toast-close" onClick={() => setShareNote(null)} aria-label="Dismiss">
              <svg viewBox="0 0 12 12" width="12" height="12" aria-hidden="true">
                <path d="M2 2l8 8M10 2l-8 8" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" />
              </svg>
            </button>
          </p>
        )}
      </div>

      <main className={builder ? "with-builder" : undefined}>
        <section className="card left">
          <div className="tabs">
            <div className="segmented" role="tablist" aria-label="How to edit the rules">
              <button role="tab" aria-selected={!builder} onClick={() => setBuilder(null)}>
                Write the rules
              </button>
              <button role="tab" aria-selected={!!builder} onClick={() => builder || openBuilder(source)}>
                Build it visually
              </button>
            </div>
            {cantSwitch && !builder && (
              <span className="tab-note">Fix the mistake marked below to open the builder.</span>
            )}
          </div>
          {builder ? (
            <>
              <Builder key={builder.key} start={builder.start} onChange={setSource} />
              <details className="rules-file">
                <summary>See the rules file the builder writes</summary>
                <Editor ref={editor} value={source} problems={problems} onChange={setSource} readOnly short />
              </details>
            </>
          ) : (
            <Editor ref={editor} value={source} problems={problems} onChange={setSource} />
          )}
          <div className={`problems${stale ? " has" : ""}`} aria-live="polite">
            {stale ? (
              problems.map((p, i) => (
                <button key={i} className="problem" onClick={() => editor.current?.goTo(p.line, p.col)}>
                  {builder ? <span>{p.message}{p.help ? `. ${p.help[0].toUpperCase()}${p.help.slice(1)}.` : ""}</span> : <pre>{p.rendered}</pre>}
                </button>
              ))
            ) : (
              ms !== null && (
                <p className="ok">
                  <span className="dot" /> Rules compiled in {ms < 1 ? "under 1" : ms.toFixed(0)} ms.{" "}
                  {builder ? "Change anything and the board follows." : "Edit them and the board follows."}
                </p>
              )
            )}
          </div>
        </section>

        <div className="card right">
          {state && (
            <>
              <section id="board-card" tabIndex={-1} aria-label="The board">
                <div className="title">
                  <h2>{state.name}</h2>
                  <p className={`status${state.outcome ? " over" : ""}`}>
                    {!state.outcome && <span className={`turn ${state.turn}`} />}
                    {status}
                  </p>
                </div>
                <Material state={state} side={top} label={who(top)} />
                <Board
                  key={state.history.length + state.name}
                  state={state}
                  flipped={flipped}
                  stale={stale}
                  waiting={computerTurn}
                  forced={hints && state.forced.length > 0}
                  ending={ending}
                  onPlayAgain={() => {
                    game.current?.reset();
                    update();
                  }}
                  onMove={(m) => {
                    game.current?.play(m);
                    update();
                  }}
                />
                <Material state={state} side={bottom} label={who(bottom)} />
                {note && (
                  <p className="forced-note" role="status">
                    {note}
                  </p>
                )}
                {stale && <p className="note">Fix the mistakes to update the board.</p>}
              </section>
              <div className="transport">
                <div className="controls">
                  <button disabled={stale || computerTurn || state.history.length < (computer === "white" ? 2 : 1)} onClick={takeBack}>
                    Take back
                  </button>
                  <button
                    disabled={stale || state.history.length === 0}
                    onClick={() => {
                      game.current?.reset();
                      update();
                    }}
                  >
                    Start over
                  </button>
                  <button onClick={() => setFlipped(!flipped)}>Flip board</button>
                  <button disabled={stale} onClick={countMoves} title="Count every sequence of moves a few turns deep (perft)">
                    Count moves
                  </button>
                </div>
                <div className="settings" role="group" aria-label="Game settings">
                  <label className="setting">
                    <span>Play</span>
                    <select value={computer ?? "none"} onChange={(e) => chooseOpponent(e.target.value)}>
                      <option value="none">with a friend</option>
                      <option value="black">White vs. computer</option>
                      <option value="white">Black vs. computer</option>
                    </select>
                  </label>
                  {computer && (
                    <label className="setting">
                      <span>Level</span>
                      <select value={level} onChange={(e) => setLevel(Number(e.target.value))}>
                        {LEVELS.map((l, i) => (
                          <option key={l.name} value={i}>
                            {l.name}
                          </option>
                        ))}
                      </select>
                    </label>
                  )}
                  <div className="setting">
                    <label htmlFor="hints-switch">Point out forced moves</label>
                    <button
                      id="hints-switch"
                      className="switch small"
                      role="switch"
                      aria-checked={hints}
                      onClick={() => {
                        setHints(!hints);
                        saveHints(!hints);
                      }}
                    >
                      <span />
                    </button>
                  </div>
                </div>
                {perft && (
                  <pre className="perft" aria-label="Move sequences by depth">
                    {perft}
                  </pre>
                )}
                {state.history.length > 0 && (
                  <ol className="history" aria-label="Moves played">
                    {state.history.map((m, i) => (
                      <li key={i}>{m}</li>
                    ))}
                  </ol>
                )}
              </div>
            </>
          )}
        </div>
      </main>

      <footer>
        Tempo compiles your rules to a move generator, in your browser, with WebAssembly.{" "}
        <a href={REPO}>Source and speed numbers on GitHub</a>, and the{" "}
        <a href={`${REPO}/blob/main/docs/language.md`}>guide to writing rules</a>.
      </footer>
    </div>
  );
}
