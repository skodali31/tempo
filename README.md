<p align="center"><img src="web/public/logo.svg" width="96" alt="Tempo logo: a metronome with a chessboard base"></p>

<h1 align="center">Tempo</h1>

<p align="center"><b>Invent a chess variant, then play it.</b><br>
Describe the rules in a short text file, or build them by clicking, and Tempo turns them
into a program that knows every legal move.</p>

<p align="center"><a href="https://skodali31.github.io/tempo/"><b>▶ Try it in your browser</b></a></p>

---

Want knights that can also move like a king? Pieces that explode when they capture? A game
you win by walking your king to the center? Normally each idea means writing a chess
program from scratch. With Tempo you describe the rules and it does the rest: it checks
them, works out every legal move, and lets you play the result.

## The playground

The [playground](https://skodali31.github.io/tempo/) runs entirely in your browser. You can:

- **Write the rules** in a text editor. The board updates as you type, and mistakes are
  underlined with a plain explanation.
- **Build it visually** instead, with no typing:
  - design a piece by clicking the squares it can reach
  - drag pieces onto the board to set up the start
  - flip switches for special rules and ways to win

  The builder writes the same rules file behind the scenes, so you can switch between
  the two at any time.
- **Play it** by dragging pieces, take moves back, or change a rule mid-game and keep
  going.
- **Start from** chess, King of the Hill, Antichess, Atomic, a 6×6 mini chess, or an
  empty board.

## What a rules file looks like

Here's most of [King of the Hill](examples/king_of_the_hill.tempo), which is chess with
one extra way to win:

```
game "King of the Hill"
board 8 by 8

piece pawn P {
  step forward quiet
  step forward 2 quiet from rank 2
  step forward-diagonal capture
  promote on rank 8 to queen rook bishop knight
}
piece knight N { leap (1, 2) }
piece queen  Q { slide all }
piece king   K { step all royal }

setup "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR"
castle kingside king e1 g1 rook h1 f1

win by checkmate
win by reaching d4 e4 d5 e5 with king
```

The [language guide](docs/language.md) explains every line. There are full examples for
[chess](examples/chess.tempo), [Antichess](examples/antichess.tempo), and
[Atomic chess](examples/atomic.tempo) too.

If something's wrong, Tempo says where and suggests a fix:

```
error: expected a direction, found 'diagnol'
 --> bishop.tempo:5:9
  |
5 |   slide diagnol
  |         ^^^^^^^
  = help: did you mean 'diagonal'?
```

## How it works

1. **Read the rules.** Tempo checks the file and explains any mistake in plain words.
2. **Simplify.** Every piece is broken into the same few building blocks: jumps, slides,
   single steps, and conditions.
3. **Run it, three ways.** The same rules can run in a simple mode that's easy to check,
   a faster mode, or turned into real Rust code for top speed.
4. **Prove it's right.** The moves are checked against known-correct answers and against
   [Fairy-Stockfish](https://github.com/fairy-stockfish/Fairy-Stockfish), a well-tested
   engine that already plays many variants.
5. **Play it.** The whole thing also compiles to WebAssembly, which is how the playground
   runs it in a browser.

## How fast is it?

The test: count every possible sequence of moves from 6 standard chess positions (16
million in total), using [chess.tempo](examples/chess.tempo), on one core of an Apple M1.
A hand-written chess engine is included for comparison.

| Mode | Positions per second | |
|---|---|---|
| Simple mode (reads the rules as it goes) | 3.2 million | |
| Faster mode (a small virtual machine) | 34 million | 10× the simple mode |
| Generated Rust code | 62 million | 1.8× the faster mode |
| Hand-written chess engine | 63 million | about the same |

**In short:** code generated from a 35-line rules file is as fast as an engine written by
hand for chess alone. Run `cargo run --release --bin compare` to measure it yourself.

Speed is checked on every commit too. CI times the new code against the commit before it,
taking turns on the same machine, and fails if any mode got more than 10% slower.

## Does it get the rules right?

Counting move sequences like this is called **perft**. A single wrong move anywhere changes
the total, so matching known counts is strong evidence the rules are right.

| Check | Result |
|---|---|
| Known chess counts | All 6 standard positions match their published counts in every mode, up to 200 million positions each |
| Known variant counts | Antichess and Atomic match their published counts in every mode |
| Agrees with Fairy-Stockfish | Chess, King of the Hill, Antichess, and Atomic list exactly the same legal moves in every position of 200 random games each (about 86,000 positions) |
| The three modes agree | Same moves in every position of 300 random chess games and 100 games of each variant |
| Random games | A fuzzer invented 23,000 random games with their own pieces, boards, and rules; the modes agreed on all 3.2 million positions played |
| No crashes | 92,000 deliberately mangled rules files all got an error message, never a crash |
| Helpful errors | 29 of 29 deliberately broken files get an error pointing to the right line |

## Challenges faced

**Matching a hand-written engine's speed.** Reading rules as you go is slow, and a
general description of pieces is slower than code written for one game. The generated
code closes the gap by storing the board as 64-bit numbers, one bit per square
(bitboards), and working out each piece's jumps and slides into lookup tables ahead of
time, so finding a piece's moves takes a few instructions instead of a loop.

**"Forward" isn't the same for both players.** A pawn moves up the board for White and
down for Black. Rather than make people write every piece twice, Tempo counts directions
and ranks from each player's own side, which meant getting that mirroring right
everywhere: moves, promotions, castling, and goal squares.

**Bugs hiding in odd combinations.** Hand-written tests only cover games someone thought
of. The fuzzer, which writes thousands of random games, found bugs right away: a move
listed twice when two of a piece's rules reached the same square, a promotion choice
counted twice, a piece promoting into a king on a square under attack, and castling setups
that made no sense. Each is fixed, with its own test.

**Atomic chess.** One capture can wipe out a cluster of pieces, which changes what counts
as check: a piece doesn't really threaten a king if capturing it would blow up its own king
too. Edge cases like that had to be right before the published move counts matched.

**Speed checks on shared machines.** GitHub's machines vary so much that the speed
ratios between modes swung by a third from run to run, which made a fixed speed target
fail at random. The fix was to build the previous commit too and time the two side by
side on the same machine, where the noise is only a few percent.

**Fitting a compiler in a web page.** Tempo had to stay small enough to download quickly.
It uses no heavy libraries (even its JSON output is hand-written), so the Tempo part of
the page is 200 KB, or 77 KB compressed.

**An easier way in than typing.** The first beginner mode was Scratch-style blocks. It
worked, but it was the biggest part of the page and still felt like programming. It was
replaced by the visual builder, where you design a piece by clicking where it can go.
Both editors share one rule: the text file is the single source of truth. The builder
rewrites the file after each change, and tests check that every example comes back from
it unchanged.

## Run it yourself

You need [Rust](https://rustup.rs/). Then, from this folder:

```bash
# Run all the tests
cargo test

# Check a rules file
cargo run --bin tempo -- check examples/chess.tempo

# Count every sequence of 5 moves in a game
cargo run --release --bin tempo -- perft examples/chess.tempo 5

# Turn a rules file into Rust code you can use in your own program
cargo run --bin tempo -- gen examples/king_of_the_hill.tempo -o king_of_the_hill.rs

# Compare the speed of every mode and the hand-written engine
cargo run --release --bin compare

# Write 2,000 random games and check them
cargo run --release --bin tempo-fuzz

# Check every example against Fairy-Stockfish (install it first,
# for example with `brew install fairy-stockfish`)
cargo run --release --bin fairy-compare
```

To run the playground locally you also need [Node.js](https://nodejs.org/), the Rust
WebAssembly target, and wasm-bindgen:

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130
cd web && npm install && npm run dev
```

## Limits

- Generated Rust code needs a board of at most 64 squares (8×8 or smaller). The other
  modes handle boards up to 16×16.
- Tempo knows which moves are legal, but not draws by repetition or the fifty-move rule.
- It can't play well on its own yet: it knows the moves, not which ones are good.

## Related work

Tempo isn't the first tool of its kind. Fairy-Stockfish lets you define variants in a
settings file, and research systems like [Ludii](https://ludii.games/) describe whole
families of board games. Tempo is a ground-up build of the full pipeline, with every part
measured.

Fairy-Stockfish is only run as a separate program to compare results. None of its code is
included here.
