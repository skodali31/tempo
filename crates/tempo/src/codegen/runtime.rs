// ---------------------------------------------------------------------------------------
// Shared runtime: this part is the same for every game. It's pasted into the generated
// file as text and is not compiled as part of the tempo crate itself.
// ---------------------------------------------------------------------------------------

/// No square, piece, or promotion.
pub const NONE: u8 = u8::MAX;

/// Move kinds.
pub const QUIET: u8 = 0;
pub const CAPTURE: u8 = 1;
pub const EN_PASSANT: u8 = 2;
pub const CASTLE: u8 = 3;

/// A position as bitboards: one bit per square, `rank * WIDTH + file`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    /// Squares holding each side's pieces (0 is White, 1 is Black).
    pub sides: [u64; 2],
    /// Squares holding each kind of piece, of either side.
    pub pieces: [u64; PIECES],
    pub side: u8,
    /// Bit `2 * castle + side` is set while that side may still castle that way.
    pub castling: u32,
    /// The square capturable en passant, the square of the piece that would be taken,
    /// and that piece's kind; all `NONE` when there is none.
    pub ep_square: u8,
    pub ep_captured: u8,
    pub ep_piece: u8,
}

/// A move. `extra` is the captured square for en passant and the castle number for
/// castling. `passed` is the square a two-square step passes over, or `NONE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub from: u8,
    pub to: u8,
    pub piece: u8,
    pub promotion: u8,
    pub kind: u8,
    pub extra: u8,
    pub passed: u8,
}

impl Move {
    pub fn is_capture(&self) -> bool {
        self.kind == CAPTURE || self.kind == EN_PASSANT
    }
}

struct Castle {
    king_from: u8,
    king_to: u8,
    rook_from: u8,
    rook_to: u8,
    /// Squares that must be empty.
    empty: u64,
    /// Squares the king stands on or crosses, which must not be attacked.
    safe: u64,
}

impl Position {
    /// Builds a position from one entry per square: `Some((side, piece))` or `None`.
    pub fn from_cells(
        cells: &[Option<(u8, u8)>],
        side: u8,
        castling: u32,
        en_passant: Option<(u8, u8, u8)>,
    ) -> Position {
        let mut pos = Position {
            sides: [0; 2],
            pieces: [0; PIECES],
            side,
            castling,
            ep_square: NONE,
            ep_captured: NONE,
            ep_piece: NONE,
        };
        for (sq, cell) in cells.iter().enumerate() {
            if let Some((s, p)) = *cell {
                pos.sides[s as usize] |= 1 << sq;
                pos.pieces[p as usize] |= 1 << sq;
            }
        }
        if let Some((square, captured, piece)) = en_passant {
            pos.ep_square = square;
            pos.ep_captured = captured;
            pos.ep_piece = piece;
        }
        pos
    }

    /// The side and kind of the piece on `sq`.
    pub fn piece_at(&self, sq: u8) -> Option<(u8, u8)> {
        let bit = 1u64 << sq;
        let side = (0..2).find(|&s| self.sides[s] & bit != 0)?;
        let piece = self.pieces.iter().position(|&b| b & bit != 0)?;
        Some((side as u8, piece as u8))
    }
}

pub fn start_position() -> Position {
    START
}

pub fn square_name(sq: u8) -> String {
    format!("{}{}", (b'a' + sq % WIDTH) as char, sq / WIDTH + 1)
}

/// UCI-style name: from, to, and the promotion piece's symbol in lowercase.
pub fn move_name(m: &Move) -> String {
    let mut s = format!("{}{}", square_name(m.from), square_name(m.to));
    if m.promotion != NONE {
        s.push(SYMBOLS[m.promotion as usize].to_ascii_lowercase());
    }
    s
}

/// The squares a ride reaches from `sq` along `ray`, up to and including the first
/// occupied one. Along a ray, square numbers only grow (`positive`) or only shrink.
#[inline(always)]
fn ride(ray: &[u64; SQUARES], sq: usize, occupied: u64, positive: bool) -> u64 {
    let r = ray[sq];
    let blockers = r & occupied;
    if blockers == 0 {
        return r;
    }
    let first = if positive {
        blockers.trailing_zeros()
    } else {
        63 - blockers.leading_zeros()
    };
    r & !ray[first as usize]
}

#[inline(always)]
fn add(out: &mut Vec<Move>, from: usize, mut targets: u64, piece: u8, kind: u8, extra: u8, passed: u8) {
    while targets != 0 {
        let to = targets.trailing_zeros() as u8;
        targets &= targets - 1;
        out.push(Move { from: from as u8, to, piece, promotion: NONE, kind, extra, passed });
    }
}

/// Like `add`, but a move onto `rank` becomes one move per piece in `promotions`.
#[inline(always)]
#[allow(clippy::too_many_arguments)]
fn add_promoting(
    out: &mut Vec<Move>,
    from: usize,
    targets: u64,
    piece: u8,
    kind: u8,
    extra: u8,
    passed: u8,
    rank: u64,
    promotions: &[u8],
) {
    add(out, from, targets & !rank, piece, kind, extra, passed);
    let mut promoting = targets & rank;
    while promoting != 0 {
        let to = promoting.trailing_zeros() as u8;
        promoting &= promoting - 1;
        for &promotion in promotions {
            out.push(Move { from: from as u8, to, piece, promotion, kind, extra, passed });
        }
    }
}

/// Whether any piece of side `by` could capture on `sq`. With explosions, a capture that
/// would blow up one of `by`'s own royal pieces doesn't count.
pub fn is_attacked(pos: &Position, sq: u8, by: u8) -> bool {
    if blast_hits_royal(pos, sq, by) {
        return false;
    }
    if by == 0 { attacked_by_white(pos, sq as usize) } else { attacked_by_black(pos, sq as usize) }
}

/// Whether a capture on `sq` would blow up a royal piece of `by`.
#[inline(always)]
fn blast_hits_royal(pos: &Position, sq: u8, by: u8) -> bool {
    if !EXPLOSIONS {
        return false;
    }
    let mut kinds = ROYAL & !SPARE;
    let mut squares = 0;
    while kinds != 0 {
        squares |= pos.pieces[kinds.trailing_zeros() as usize];
        kinds &= kinds - 1;
    }
    squares & pos.sides[by as usize] & BLAST[sq as usize] != 0
}

/// Like `is_attacked`, but only along lines from `sq` that pass a square in `through`.
fn attacked_through(pos: &Position, sq: u8, by: u8, through: u64) -> bool {
    if blast_hits_royal(pos, sq, by) {
        return false;
    }
    if by == 0 {
        attacked_by_white_through(pos, sq as usize, through)
    } else {
        attacked_by_black_through(pos, sq as usize, through)
    }
}

/// Squares holding `side`'s royal pieces.
fn royals(pos: &Position, side: usize) -> u64 {
    let mut kinds = ROYAL;
    let mut squares = 0;
    while kinds != 0 {
        squares |= pos.pieces[kinds.trailing_zeros() as usize];
        kinds &= kinds - 1;
    }
    squares & pos.sides[side]
}

fn any_attacked(pos: &Position, mut squares: u64, by: u8) -> bool {
    while squares != 0 {
        if is_attacked(pos, squares.trailing_zeros() as u8, by) {
            return true;
        }
        squares &= squares - 1;
    }
    false
}

pub fn in_check(pos: &Position) -> bool {
    any_attacked(pos, royals(pos, pos.side as usize), pos.side ^ 1)
}

/// Moves that follow the movement rules but may leave a royal piece attacked.
pub fn pseudo_legal_moves(pos: &Position, out: &mut Vec<Move>) {
    if pos.side == 0 { moves_white(pos, out) } else { moves_black(pos, out) }
    castling_moves(pos, out);
}

fn castling_moves(pos: &Position, out: &mut Vec<Move>) {
    let us = pos.side as usize;
    let occupied = pos.sides[0] | pos.sides[1];
    for (i, castle) in CASTLES.iter().enumerate() {
        let c = &castle[us];
        if pos.castling & (1 << (2 * i + us)) == 0
            || pos.sides[us] & (1 << c.rook_from) == 0
            || occupied & c.empty != 0
        {
            continue;
        }
        let Some((side, king)) = pos.piece_at(c.king_from) else { continue };
        if side as usize != us || ROYAL & (1 << king) == 0 || any_attacked(pos, c.safe, pos.side ^ 1) {
            continue;
        }
        out.push(Move {
            from: c.king_from,
            to: c.king_to,
            piece: king,
            promotion: NONE,
            kind: CASTLE,
            extra: i as u8,
            passed: NONE,
        });
    }
}

/// Whether a win rule other than checkmate or running out of moves has ended the game:
/// the side to move has lost every piece of a kind it must not lose, or a piece stands
/// on a square it wins by reaching.
pub fn game_over(pos: &Position) -> bool {
    let mut kinds = EXTINCTION;
    while kinds != 0 {
        if pos.pieces[kinds.trailing_zeros() as usize] & pos.sides[pos.side as usize] == 0 {
            return true;
        }
        kinds &= kinds - 1;
    }
    GOALS.iter().any(|&(piece, squares)| {
        (0..2).any(|side| pos.pieces[piece] & pos.sides[side] & squares[side] != 0)
    })
}

/// Fills `out` with the legal moves: those that leave no royal piece of the mover attacked;
/// none once the game is over. With forced captures, only the captures are kept if there
/// are any.
pub fn legal_moves_into(pos: &Position, out: &mut Vec<Move>) {
    out.clear();
    if game_over(pos) {
        return;
    }
    pseudo_legal_moves(pos, out);
    if ROYAL != 0 {
        keep_royals_safe(pos, out);
    }
    if REPEATS {
        merge_repeats(out);
    }
    if FORCED_CAPTURES && out.iter().any(Move::is_capture) {
        out.retain(Move::is_capture);
    }
}

/// Lists each move once when two of a piece's moves land on the same square. A move is its
/// from square, to square, and promotion; when the copies differ, the one that does more
/// wins: en passant, then castling, then a step that allows en passant.
fn merge_repeats(moves: &mut Vec<Move>) {
    fn rank(m: &Move) -> u8 {
        match m.kind {
            EN_PASSANT => 3,
            CASTLE => 2,
            _ => (m.passed != NONE) as u8,
        }
    }
    let mut i = 0;
    while i < moves.len() {
        let m = moves[i];
        match moves[..i]
            .iter()
            .position(|k| (k.from, k.to, k.promotion) == (m.from, m.to, m.promotion))
        {
            Some(j) => {
                if rank(&m) > rank(&moves[j]) {
                    moves[j] = m;
                }
                moves.remove(i);
            }
            None => i += 1,
        }
    }
}

/// Drops the moves that leave a royal piece of the mover attacked. With explosions, a
/// capture may not blow up one of the mover's own royal pieces, and one that blows up an
/// enemy royal piece ends the game, so it's always allowed.
fn keep_royals_safe(pos: &Position, out: &mut Vec<Move>) {
    let us = pos.side;
    let them = us ^ 1;
    let in_check = any_attacked(pos, royals(pos, us as usize), them);
    let mine = royals(pos, us as usize).count_ones();
    let theirs = royals(pos, them as usize).count_ones();
    out.retain(|m| {
        let next = make(pos, m);
        let explodes = EXPLOSIONS && m.is_capture();
        if explodes {
            if royals(&next, us as usize).count_ones() < mine {
                return false;
            }
            if royals(&next, them as usize).count_ones() < theirs {
                return true;
            }
        }
        let mut squares = royals(&next, us as usize);
        // Out of check, an ordinary move by a non-royal piece can only expose a royal
        // piece along a line through the square it left. An explosion can open more, and
        // a promotion can create a new royal piece.
        let only_line = !in_check
            && !explodes
            && m.kind <= CAPTURE
            && m.promotion == NONE
            && ROYAL & (1 << m.piece) == 0;
        while squares != 0 {
            let sq = squares.trailing_zeros() as u8;
            squares &= squares - 1;
            let attacked = if only_line {
                attacked_through(&next, sq, them, 1 << m.from)
            } else {
                is_attacked(&next, sq, them)
            };
            if attacked {
                return false;
            }
        }
        true
    });
}

pub fn legal_moves(pos: &Position) -> Vec<Move> {
    let mut moves = Vec::new();
    legal_moves_into(pos, &mut moves);
    moves
}

/// The position after `m`.
pub fn make(pos: &Position, m: &Move) -> Position {
    let mut next = *pos;
    let us = pos.side as usize;
    let (from, to) = (1u64 << m.from, 1u64 << m.to);
    next.sides[us] &= !from;
    next.pieces[m.piece as usize] &= !from;
    let taken = match m.kind {
        CAPTURE => to,
        EN_PASSANT => 1u64 << m.extra,
        _ => 0,
    };
    if taken != 0 {
        next.sides[us ^ 1] &= !taken;
        for b in next.pieces.iter_mut() {
            *b &= !taken;
        }
    }
    if m.kind == CASTLE {
        let c = &CASTLES[m.extra as usize][us];
        let (rf, rt) = (1u64 << c.rook_from, 1u64 << c.rook_to);
        if let Some((_, rook)) = pos.piece_at(c.rook_from) {
            next.pieces[rook as usize] = (next.pieces[rook as usize] & !rf) | rt;
        }
        next.sides[us] = (next.sides[us] & !rf) | rt;
    }
    next.sides[us] |= to;
    let placed = if m.promotion != NONE { m.promotion } else { m.piece };
    next.pieces[placed as usize] |= to;
    if m.passed != NONE {
        next.ep_square = m.passed;
        next.ep_captured = m.to;
        next.ep_piece = m.piece;
    } else {
        next.ep_square = NONE;
        next.ep_captured = NONE;
        next.ep_piece = NONE;
    }
    next.castling &= RIGHTS_KEPT[m.from as usize] & RIGHTS_KEPT[m.to as usize];
    if EXPLOSIONS && taken != 0 {
        // The capturing piece and everything around it, except the spared kinds.
        let mut spared = 0;
        let mut kinds = SPARE;
        while kinds != 0 {
            spared |= next.pieces[kinds.trailing_zeros() as usize];
            kinds &= kinds - 1;
        }
        let blast = (BLAST[m.to as usize] & (next.sides[0] | next.sides[1]) & !spared) | to;
        next.sides[0] &= !blast;
        next.sides[1] &= !blast;
        for b in next.pieces.iter_mut() {
            *b &= !blast;
        }
        let mut squares = blast;
        while squares != 0 {
            next.castling &= RIGHTS_KEPT[squares.trailing_zeros() as usize];
            squares &= squares - 1;
        }
    }
    next.side ^= 1;
    next
}

/// Counts move sequences of length `depth`, reusing one move list per level.
pub fn perft(pos: &Position, depth: u32) -> u64 {
    let mut lists = vec![Vec::with_capacity(64); depth as usize];
    perft_with(pos, depth, &mut lists)
}

fn perft_with(pos: &Position, depth: u32, lists: &mut [Vec<Move>]) -> u64 {
    if depth == 0 {
        return 1;
    }
    let (list, rest) = lists.split_first_mut().unwrap();
    legal_moves_into(pos, list);
    if depth == 1 {
        return list.len() as u64;
    }
    list.iter().map(|m| perft_with(&make(pos, m), depth - 1, rest)).sum()
}
