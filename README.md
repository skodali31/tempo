# Tempo

**Invent a chess variant by writing its rules in a short text file. Tempo turns that file
into a program that knows every legal move.**

Want knights that can also move like a king? Pieces that explode when they capture? A game
you win by getting your king to the center? Instead of writing a chess program from
scratch for each idea, you describe the rules and Tempo does the rest.

> **Status:** in progress. Tempo can read a rules file and generate every legal move from
> it, in a simple mode and a faster one. Turning rules into Rust code comes next.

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

## Progress

- [x] A hand-written standard chess engine, to measure speed and correctness against
- [x] The rules language and helpful error messages
- [x] Running rules files (the simple mode)
- [x] The faster mode
- [ ] Turning rules into Rust code, with speed comparisons across all three
- [ ] Variants: King of the Hill, Antichess, and Atomic, tested against Fairy-Stockfish
- [ ] The web playground

## Results so far

**The hand-written chess engine** (the yardstick):

| What | Result |
|---|---|
| Correct moves | All 6 standard test positions match their published move counts exactly, about 594 million positions in total |
| Agrees with another engine | Same move counts as [python-chess](https://github.com/niklasf/python-chess) on 1,000 positions from random games |
| Speed | About 63 million positions per second on an Apple M1, using one core |

**Tempo running [chess.tempo](examples/chess.tempo)** in the simple mode:

| What | Result |
|---|---|
| Correct moves | All 6 standard test positions match their published counts, up to 20 million positions each |
| Agrees with the hand-written engine | Exactly the same legal moves in every position of 300 random games (over 10,000 positions) |
| Speed | About 3.3 million positions per second, roughly 19 times slower than the hand-written engine. The faster modes aim to close that gap |
| Clear errors | 25 out of 25 deliberately broken rules files get an error that points to the right line and explains the problem |

**Tempo running [chess.tempo](examples/chess.tempo)** in the faster mode, which compiles
each piece's moves into a short list of instructions for a small virtual machine:

| What | Result |
|---|---|
| Correct moves | All 6 standard test positions match their published counts, up to 200 million positions each |
| Agrees with the simple mode | Exactly the same legal moves and the same resulting position after every move of 300 random chess games, plus 100 games each of King of the Hill, Antichess, and Atomic |
| Speed | About 29 million positions per second: roughly 9 times faster than the simple mode, and about 2 times slower than the hand-written engine |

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

# The same with the hand-written engine, and its speed test on all the test positions
cargo run --release --bin perft -- 5
cargo run --release --bin perft -- bench
```

Counting move sequences like this is called **perft**. Chess programmers use it to test
move generators, since a single wrong move changes the total.

## Limits

- Boards can have at most 64 squares (8×8 or smaller) for the fastest mode.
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
