# The Tempo language

A rules file describes one game. Each line starts with a keyword, and `#` starts a
comment. Line breaks and spacing don't matter.

Directions and ranks are counted **from each player's own side**. "Forward" is up the
board for White and down for Black, and "rank 2" is the second row from that player's
edge. Squares (like `e1`) are written from White's side; Black gets the mirror image.

## The game

| Line | Meaning |
|---|---|
| `game "Chess"` | The game's name |
| `board 8 by 8` | Width, then height. Up to 16 by 16 |
| `setup "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR"` | The starting position, top row first. Capital letters are White, small letters are Black, numbers count empty squares |

## Pieces

```
piece knight N { leap (1, 2) }
```

A piece has a name, a one-letter symbol (used in `setup`), and a list of moves inside
`{ }`:

| Move | Meaning |
|---|---|
| `step DIRECTIONS` | Move one square |
| `step DIRECTIONS 2` | Move exactly two squares in a straight line; the square in between must be empty |
| `slide DIRECTIONS` | Move any distance until blocked |
| `slide DIRECTIONS up to 3` | Same, but at most 3 squares |
| `leap (1, 2)` | Jump 1 one way and 2 the other, in every direction, over anything in between |

Directions: `orthogonal` (up, down, left, right), `diagonal`, `all` (both), `forward`,
`backward`, `sideways`, `forward-diagonal`, `backward-diagonal`. You can list several:
`slide orthogonal diagonal`.

Add any of these after a move:

| Modifier | Meaning |
|---|---|
| `quiet` | Only to an empty square (no capturing) |
| `capture` | Only when capturing |
| `from rank 2` | Only from that rank |

And these as their own lines inside the piece:

| Line | Meaning |
|---|---|
| `royal` | This piece can be checked and checkmated, like a king |
| `promote on rank 8 to queen rook` | Reaching that rank turns it into one of those pieces |

## Special rules

| Line | Meaning |
|---|---|
| `castle kingside king e1 g1 rook h1 f1` | A castling move: where the king and rook start and land |
| `rule en-passant` | Pawns that step two squares can be captured in passing |
| `rule forced-captures` | If you can capture, you must |
| `rule explosions radius 1 spare pawn` | Captures explode, removing nearby pieces except pawns |

## Winning

| Line | Meaning |
|---|---|
| `win by checkmate` | Checkmate the royal piece |
| `win by no-moves` | Win when you have no legal moves left |
| `win by capturing king` | Capture that piece |
| `win by reaching d4 e4 d5 e5 with king` | Get that piece to one of those squares |
| `draw by stalemate` | No legal moves while not in check is a draw |
| `draw by repetition` | The same position with the same player to move a third time is a draw |
| `draw by fifty-moves` | Fifty moves each with no capture and no move by a piece that promotes is a draw |

A file can have several `win` lines; any one of them wins.
