# Tempo

**Invent a chess variant by writing its rules in a short text file. Tempo turns that file
into a program that knows every legal move.**

Want knights that can also move like a king? Pieces that explode when they capture? A game
you win by getting your king to the center? Instead of writing a chess program from
scratch for each idea, you describe the rules and Tempo does the rest.

> **Status:** every planned piece works. Tempo can read a rules file and generate every legal move from
> it in all three modes, including the full rules of King of the Hill, Antichess, and
> Atomic, and agrees with Fairy-Stockfish on every variant. A fuzzer writes random rules
> files to hunt for crashes and disagreements. A web playground lets you edit rules and
> play the result in your browser, by typing or with drag-and-drop blocks.

## What a rules file looks like

Here's most of [King of the Hill](examples/king_of_the_hill.tempo), which is chess plus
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

1. **Read the rules.** Tempo checks the file and, if something is wrong, says which line
   and why, in plain words.
2. **Simplify.** Every piece is broken into the same few building blocks: jumps, slides,
   single steps, and conditions.
3. **Run it, three ways.** The same rules can run in a simple, easy-to-check mode; a
   faster mode; or turned into real Rust code for top speed. Comparing the three shows how
   much each step speeds things up.
4. **Prove it's right.** Tempo's moves are checked against known-correct move counts and
   against [Fairy-Stockfish](https://github.com/fairy-stockfish/Fairy-Stockfish), a
   well-tested engine that already plays many variants.
5. **Play it.** A web page lets you edit rules and play the result in your browser.
   Beginners can build rules from drag-and-drop blocks instead of typing, Scratch-style,
   and see the text version of the file fill in as they go.

## Progress

- [x] A hand-written standard chess engine, to measure speed and correctness against
- [x] The rules language and helpful error messages
- [x] Running rules files (the simple mode)
- [x] The faster mode
- [x] Turning rules into Rust code, with speed comparisons across all three
- [x] Variants: King of the Hill, Antichess (forced captures), and Atomic (explosions)
- [x] Testing every variant against Fairy-Stockfish
- [x] A fuzzer that writes random rules files
- [x] The web playground: edit rules and play the game in your browser
- [x] A block-based beginner mode for the playground

## Results so far

### Speed

All three modes running [chess.tempo](examples/chess.tempo), next to the hand-written
engine. Each one counts every move sequence from the 6 standard test positions, 16
million in total, on an Apple M1 using one core:

| Mode | Positions per second | Compared with the one above |
|---|---|---|
| Simple mode (reads the rules as it goes) | 3.2 million | |
| Faster mode (instructions for a small virtual machine) | 34 million | 10 times faster |
| Generated Rust code | 62 million | 1.8 times faster |
| Hand-written chess engine | 63 million | about the same |

So Tempo's generated code is as fast as an engine written by hand for chess alone, while
working from a 35-line rules file. Run `cargo run --release --bin compare` to measure it
yourself.

Every commit is also checked for speed. CI builds the commit before it too, runs the two
in turns on the same machine, and fails if any of Tempo's modes got more than 10% slower.
Making the generated code 16% slower fails it, while the noise between runs is a few
percent. Comparing two commits on one machine matters: GitHub's machines differ enough
that the speed ratios between modes swing by a third from run to run, so those ratios
are only checked against loose safety floors.

### Correctness

| What | Result |
|---|---|
| Published counts | All 6 standard test positions match their published move counts in every mode: up to 200 million positions each for the faster mode and the generated code, 20 million for the simple mode, and about 594 million in total for the hand-written engine |
| Variant counts | Antichess and Atomic match their published move counts in every mode: from the start position for both, and in two busy middlegames for Atomic |
| Modes agree with each other | The faster mode and the generated code produce exactly the same legal moves and positions as the simple mode in every position of 300 random chess games, plus 100 games each of King of the Hill, Antichess, and Atomic |
| Agrees with Fairy-Stockfish | Chess, King of the Hill, Antichess, and Atomic list exactly the same legal moves as Fairy-Stockfish in every position of 200 random games each (about 86,000 positions), and match its move counts three moves deep every 10 moves (about 62 million move sequences) |
| Agrees with other engines | The simple mode matches the hand-written engine in every position of 300 random games, and the hand-written engine matches [python-chess](https://github.com/niklasf/python-chess) on 1,000 positions |
| Random games | The fuzzer wrote 23,000 random games with their own pieces, boards, and rules. The simple and faster modes agreed on all 3.2 million positions it played through, and on 600 million perft move sequences. 64 more random games are compiled to Rust on every build and tested against the simple mode |
| No crashes | 92,000 deliberately mangled rules files all got error messages, never a crash |
| Wrong counts fail CI | Every commit runs the full test suite, so a change that breaks a move count fails before it can land |
| Clear errors | 29 out of 29 deliberately broken rules files get an error that points to the right line and explains the problem |

The fuzzer earned its keep right away. It found a move listed twice when two of a
piece's rules reach the same square, a promotion choice named twice counting twice, a
piece promoting into a royal piece on an attacked square in two of the modes, and
castling setups that made no sense. All are fixed, with a small test for each.

### Playground

The playground runs Tempo itself in the browser, compiled to WebAssembly. The Tempo part
of the page is 188 KB (73 KB compressed), and an edited rules file turns into a playable
board in a few milliseconds, so the board updates as you type. If you change a rule
mid-game, the moves played so far are replayed under the new rules for as long as they're
still legal. Mistakes are underlined in the editor with the same messages the command
line gives.

Beginners can switch to blocks instead of typing. Each block is one line of the rules
file, and the file is rewritten from the blocks after every change, so the text and the
board follow along as blocks are dragged in. Switching back and forth loses nothing but
comments at the end of a line: all four example games come back from blocks as the same
game, comments included. A mistake shows up as a warning on the block that caused it.
The block editor is the biggest part of the page (200 KB compressed), so it only loads
when someone opens it.

## Try it

You need [Rust](https://rustup.rs/). Then, from this folder:

```bash
# Run all the tests
cargo test

# Check a rules file
cargo run --bin tempo -- check examples/chess.tempo

# Count every possible sequence of 5 moves in a rules file's game
cargo run --release --bin tempo -- perft examples/chess.tempo 5

# The same in the simple mode, to compare speed
cargo run --release --bin tempo -- perft examples/chess.tempo 5 --mode interp

# Turn a rules file into Rust code you can use in your own program
cargo run --bin tempo -- gen examples/king_of_the_hill.tempo -o king_of_the_hill.rs

# Compare the speed of every mode and the hand-written engine
cargo run --release --bin compare

# The same, failing if a mode is far too slow next to the others (as CI does)
cargo run --release --bin compare -- --gate

# Fuzz: write 2,000 random games and check them (add --seed N to replay one)
cargo run --release --bin tempo-fuzz

# Check every example game against Fairy-Stockfish (install it first, for example with
# `brew install fairy-stockfish`)
cargo run --release --bin fairy-compare
```

To run the playground you also need [Node.js](https://nodejs.org/), the Rust WebAssembly
target, and wasm-bindgen:

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130
cd web && npm install && npm run dev

# The playground's own tests (from this folder)
npm --prefix web test
```

Counting move sequences like this is called **perft**. Chess programmers use it to test
move generators, since a single wrong move changes the total.

## Limits

- Generated Rust code needs a board of at most 64 squares (8×8 or smaller). The other
  modes handle boards up to 16×16.
- Tempo checks which moves are legal. It doesn't handle draws by repetition or the
  fifty-move rule.
- It can't play well on its own yet. It knows the moves but not which ones are good.

## Related work

Tempo isn't the first tool of its kind. Fairy-Stockfish lets you define variants in a
settings file, and research systems like [Ludii](https://ludii.games/) describe whole
families of board games. Tempo is a ground-up build of the full pipeline, with every
part measured.

Fairy-Stockfish is only run as a separate program to compare results. None of its code is
included here.
