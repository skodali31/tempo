# Tempo

A small language for describing chess variants, and a compiler that turns a rules file
into a fast move generator.

> Status: early setup. Nothing below the "Results" heading has been measured yet.

You write a short rules file: the board size, how each piece moves, special rules like
castling or explosions, and how the game is won. Tempo parses and checks it, gives clear
errors, and runs it three ways: a tree-walking interpreter, a bytecode VM, and generated
Rust that uses bitboards. Correctness is checked with perft node counts and by comparing
legal moves against Fairy-Stockfish; speed is measured for every backend.

Tempo isn't new: Fairy-Stockfish defines variants in a config file, and systems like Ludii
and Ludax describe whole families of games. The point here is building the full compiler
and measuring it.

## How it works

1. **Front end.** A hand-written lexer and recursive-descent parser, semantic checks, and
   errors that give the line, column, and a plain explanation.
2. **IR.** One shared form that breaks every piece into leaps, slides, steps, conditions,
   and effects.
3. **Backends.** An interpreter (the correctness reference), a bytecode VM, and a code
   generator that emits Rust bitboard move generation for boards of 64 squares or fewer.
4. **Checks.** Perft against published counts, differential tests against Fairy-Stockfish
   over random games, and a fuzzer for the compiler.
5. **Playground.** The interpreter compiled to WebAssembly with a React + TypeScript editor
   and a playable board.

## Repo layout

```
crates/baseline/   hand-written standard chess move generator (speed target, second oracle)
```

More crates (front end, IR, backends, test harness) arrive as they're built.

The baseline uses bitboards, compile-time attack tables, ray-based sliding attacks, and
make/unmake. It generates pseudo-legal moves and drops any that leave the king in check.

## Setup

Requires [Rust](https://rustup.rs/) (stable; `rust-toolchain.toml` picks the version).

```bash
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --all
```

## Usage

```bash
# Perft from the start position, or any FEN; --divide splits the count by first move
cargo run --release --bin perft -- 5
cargo run --release --bin perft -- --fen "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1" --divide 4

# Check every reference position at full depth and report nodes per second
cargo run --release --bin perft -- bench

# The deep perft tests (about 600 million nodes)
cargo test --release -- --ignored
```

## Results

Only numbers that were actually measured, on one stated machine.

| Metric | How it's measured | Result |
|---|---|---|
| Perft correctness | Node counts vs published values for the reference positions | Baseline: all 6 Chess Programming Wiki positions match at depth 5–6 (593,631,134 nodes). Interpreter and generated code: TBD |
| Differential agreement | Positions compared with Fairy-Stockfish per variant; disagreements sorted into Tempo bugs, table errors, real rule differences | TBD |
| Backend speed | Perft nodes/s: interpreter, VM, generated code, hand-written baseline | Baseline: 62.6 M nodes/s (median of 3 `perft bench` runs, Apple M1, one thread, bulk counting at the last ply). Others: TBD |
| Speedup ratios | Generated vs interpreter; generated vs hand-written | TBD |
| Compile time and code size | Seconds to compile a rules file; lines of generated code per variant | TBD |
| Fuzz results | Rules files run, crashes (target 0), clear errors | TBD |
| Error quality | Share of 20 broken files where the error points to the right line and names the problem | TBD |
| Rules size | Lines of Tempo per variant vs a hand-written version | TBD |
| Playground load | WebAssembly bundle size; time from editing a rule to a playable game | TBD |
| Regression gate | Whether CI fails a commit that breaks perft or slows generated code | TBD |

Bulk counting means perft returns the size of the move list at depth 1 instead of playing
each move, which is the usual way perft speed is reported.

## Limits

- The bitboard backend handles boards of up to 64 squares.
- Perft and the differential tests check move generation, not full game rules (repetition,
  the fifty-move rule, insufficient material).
- Only the variants encoded so far are supported.
- It's a move generator, not a playing engine, unless a search is added.

## Licensing notes

Fairy-Stockfish is GPLv3. Tempo runs it as a separate reference program and compares
outputs; none of its code is copied here.
