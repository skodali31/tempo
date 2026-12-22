# Tempo

**Invent a chess variant, then play it.** Describe the rules in a short text file, or
build them by clicking, and Tempo turns them into a program that knows every legal move.

**[Try it in your browser](https://skodali31.github.io/tempo/)**

[![King of the Hill, with move history on the left, legal knight moves marked with ivory rings and the visual builder on the right](docs/images/tempo-playground-ruby.png)](https://skodali31.github.io/tempo/)

Want knights that also move like a king, or pieces that explode when they capture?
Instead of writing a chess program for each idea, you describe the rules and Tempo does
the rest. In the playground you can type the rules or build them visually, then play the
result right away, against a friend or the computer. The board updates as you edit, and
the Share button gives you a link that opens your variant for anyone.

On a Mac you can keep Tempo as an app with its own window and Dock icon: in Safari choose
**File › Add to Dock**, or in Chrome or Edge press **Install** at the top of the page. After
you've opened it a couple of times, it works offline too.

## Play and review moves

Select a piece to light up its legal destinations, then click a square or drag the
piece there. On wide screens the two panel buttons in the header let you hide the
move list or the rules editor for a larger board.

Use **Previous move** and **Next move** below the board, drag the timeline or select
a move in the list to inspect an earlier position. **Back to game** returns to the
latest position. **Take back** undoes a move, including the computer’s reply if it
has played one.

Under **Opponent**, choose a side to play against the computer. The four levels
are Adagio (easy), Andante (medium), Allegro (hard) and Presto (hardest).

Captured pieces and the material lead appear beside each player's name. When the rules
leave only a few moves, such as a check or a capture you have to make, a note under the
board says why. Turn that off with **Forced move hints**.

When a piece promotes, pick its replacement from the pictures beside the square. When
the game ends, a card on the board shows the result, with **Play again** and
**View board**.

On desktop, **Move trace** below the history shows the current position as a
miniature grid. Click it to replay the last move, or select an earlier move in
the history to see its path.

## Chess clock

Choose **Clock** in the opponent panel to start a timed game. Pick a preset such as 3 + 2 or 15 + 10, or set minutes and
seconds per player and the seconds each player earns after completing a move.
For example, 5:00 + 3s gives each side five minutes and adds three seconds
after every legal move, including premoves. Set the increment to zero for a
fixed time limit.

The countdown starts after your first move, even if the computer opens as White.
Use **Pause clock** below the board to freeze both clocks and play, including
computer replies and queued premoves. **Resume clock** continues the game.
Review also pauses both clocks. Taking back a move restores the previous times.
Starting a timed or untimed game resets the board.

## Premoves and board annotations

While the computer thinks, keep clicking or dragging your pieces to queue moves.
To queue a recapture, target the square your own piece occupies. If the opponent
leaves it alone, the illegal recapture clears the queue.
To move a piece twice, start from its projected square. Each input gives you
another 1.2 seconds to continue. Gold numbers show the planned destinations.

**Right-click once** anywhere on the board to cancel the whole queue. Escape and
the on-screen cancel button also work. **Undo last** removes just the last step.
Tempo checks each move when your turn arrives. An illegal step clears the rest.
If you have several promotion options, Tempo waits for your choice.

**Right-drag** between squares to draw an arrow without cancelling premoves.
With no queue or selection, right-click a square to highlight it. Hold Shift for
green, Alt for blue or Ctrl for gold. Repeat a gesture to remove that mark, or
left-click the board to clear the drawings.

![Five premoves queued while Black thinks, with a red arrow drawn from b3 to g5](docs/images/premove.png)

## Save a variant and play it later

Start from a game or choose **Blank board**. Edit the rules in either editor, then
open **My rules**, enter a name and choose **Save rules**. Tempo keeps named copies
in this browser, separate from the draft it restores when you reload. Choose **Open**
to start a fresh game from a saved copy. Saving under a different name keeps both versions.

Use **Export .tempo** to download the current rules or **Export** beside a saved game.
The file is plain text and includes the variant name. To play it elsewhere, choose
**My rules → Import file**. Tempo checks the rules before asking to replace your draft.
Choose **Save rules** on the new device to keep a local copy.

Only the rules travel with the file. Move history and opponent settings stay out of it.
Clearing site data removes local copies, so export games you want to keep.

![The My rules dialog with a saved variant and options to open, export or delete it](docs/images/library.png)

## A rules file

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
piece bishop B { slide diagonal }
piece rook   R { slide orthogonal }
piece queen  Q { slide all }
piece king   K { step all royal }

setup "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR"

win by checkmate
win by reaching d4 e4 d5 e5 with king
```

The [language guide](docs/language.md) explains every line, and [examples](examples/)
has full chess, King of the Hill, Antichess, and Atomic, plus Hillside Scramble, an
invented game with zebras, camels and a centre-square win. The playground adds Mini Chess
and a blank board to start from. Mistakes get a clear message
pointing to the line, with a suggested fix.

## How fast is it?

Tempo can run rules three ways. Here's each one counting every move sequence from 6
standard chess positions (16 million in total) on one core of an Apple M1, next to a
chess engine written by hand:

| Mode | Positions per second |
|---|---|
| Simple mode (reads the rules as it goes) | 3.2 million |
| Faster mode (a small virtual machine) | 34 million |
| Generated Rust code | 62 million |
| Hand-written chess engine | 63 million |

So code generated from a 37-line rules file is as fast as an engine built for chess
alone. CI also checks every commit and fails if any mode gets more than 10% slower.

## Does it get the rules right?

- All 6 standard chess positions match their published move counts in every mode, and so
  do Antichess and Atomic.
- Chess, King of the Hill, Antichess, and Atomic list exactly the same legal moves as
  [Fairy-Stockfish](https://github.com/fairy-stockfish/Fairy-Stockfish), a well-tested
  variant engine, across about 86,000 positions.
- A fuzzer invented 23,000 random games with their own pieces and rules, and all three
  modes agreed on every one of the 3.2 million positions played.
- 92,000 deliberately broken rules files all got an error message, never a crash.

## Challenges faced

- **Speed.** Matching a hand-written engine meant storing the board as 64-bit numbers,
  one bit per square, with each piece's moves worked out into lookup tables ahead of time.
- **"Forward" differs for each player.** Directions are counted from each player's own
  side, so pieces are written once, and that mirroring had to be right everywhere.
- **Bugs in odd combinations.** The fuzzer found bugs no hand-written test covered, like a
  move listed twice when two rules reached the same square. Each now has its own test.
- **Atomic chess.** One capture can blow up a cluster of pieces, which changes what
  counts as check. Those edge cases had to be right before the counts matched.
- **Noisy speed checks.** GitHub's machines vary a lot between runs, so CI times each
  commit against the one before it on the same machine instead of using fixed targets.
- **An opponent that knows no chess.** The computer has to play variants nobody has
  written yet, so it works out each piece's value from how many squares it can reach,
  and takes wins and losses straight from the rules file.
- **Premoves in games with unknown rules.** You can queue moves before the computer
  replies, but nobody knows yet which will be legal. Tempo shows where the pieces would
  land, then checks each move against the real rules when its turn comes.
- **An easier way in.** The first beginner mode was Scratch-style blocks, but it was large
  and still felt like programming. The visual builder replaced it.

## Run it yourself

You need [Rust](https://rustup.rs/). From this folder:

```bash
cargo test                                                  # run all the tests
cargo run --bin tempo -- check examples/chess.tempo         # check a rules file
cargo run --release --bin tempo -- perft examples/chess.tempo 5   # count move sequences
cargo run --release --bin compare                           # compare speeds
```

For the playground you also need [Node.js](https://nodejs.org/):

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130
cd web && npm install && npm run dev
```

## Limits

- Generated Rust code works on boards up to 8×8; the other modes go up to 16×16.
- The computer opponent only looks a few moves ahead, so a strong player will beat it.

Fairy-Stockfish is only run as a separate program to compare results; none of its code is
included here.
