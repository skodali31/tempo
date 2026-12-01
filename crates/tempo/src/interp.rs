//! The interpreter: generates moves by walking the IR atoms on a plain array board.
//!
//! It's the simplest backend and the correctness reference for the faster ones. A move
//! is legal if, after playing it, none of the mover's royal pieces is attacked. A square
//! is attacked if some enemy atom that can capture reaches it. Positions are copied on
//! every move (copy-make), so nothing needs to be undone.
//!
//! With forced captures, a player who can capture must. With explosions, every capture
//! also destroys the capturing piece and the pieces around it (Atomic).

use crate::check::{MoveMode, Side, WinRule};
use crate::ir::{Atom, Program, Reach};
use crate::parser::parse_square;

/// A square index: `rank * width + file`.
pub type Sq = u8;

/// The largest board is 16 by 16.
const CELLS: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveKind {
    Normal,
    EnPassant { captured: Sq },
    Castle { index: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub from: Sq,
    pub to: Sq,
    pub piece: u8,
    pub promotion: Option<u8>,
    pub capture: bool,
    pub kind: MoveKind,
    /// The square jumped over by a two-square step, which becomes capturable en passant.
    pub passed: Option<Sq>,
}

/// How a game ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Win(Side, WinReason),
    Draw(DrawReason),
}

/// Why a game was drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawReason {
    /// The player to move has no legal moves and isn't in check.
    NoMoves,
    /// The same position came up a third time (`draw by repetition`).
    Repetition,
    /// Fifty moves each without a capture or a promoting piece moving
    /// (`draw by fifty-moves`).
    FiftyMoves,
}

/// Which `win` line decided the game. Pieces are indexes into [`Program::pieces`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WinReason {
    Checkmate,
    /// The winner ran out of moves (`win by no-moves`).
    NoMoves,
    /// The loser has no piece of this kind left.
    Captured(usize),
    /// The winner's piece of this kind reached a goal square.
    Reached(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct EnPassant {
    pub(crate) square: Sq,
    pub(crate) captured: Sq,
    pub(crate) piece: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub(crate) cells: [Option<(Side, u8)>; CELLS],
    pub(crate) side: Side,
    /// Bit `2 * castle + side` is set while that side may still castle that way.
    pub(crate) castling: u32,
    pub(crate) ep: Option<EnPassant>,
}

impl Position {
    pub fn side_to_move(&self) -> Side {
        self.side
    }

    pub fn at(&self, sq: Sq) -> Option<(Side, u8)> {
        self.cells[sq as usize]
    }

    /// Castling rights: bit `2 * castle + side` is set while that side may castle that way.
    pub fn castling_rights(&self) -> u32 {
        self.castling
    }

    /// The square capturable en passant, the square of the piece that would be taken,
    /// and that piece's kind.
    pub fn en_passant(&self) -> Option<(Sq, Sq, u8)> {
        self.ep.map(|ep| (ep.square, ep.captured, ep.piece))
    }
}

impl Program {
    fn square(&self, file: i32, rank: i32) -> Option<Sq> {
        let (w, h) = (self.width as i32, self.height as i32);
        ((0..w).contains(&file) && (0..h).contains(&rank)).then(|| (rank * w + file) as Sq)
    }

    fn coords(&self, sq: Sq) -> (i32, i32) {
        let w = self.width as i32;
        (sq as i32 % w, sq as i32 / w)
    }

    /// Rank counted from `side`'s own edge.
    fn relative_rank(&self, sq: Sq, side: Side) -> u8 {
        let rank = self.coords(sq).1 as u8;
        match side {
            Side::White => rank,
            Side::Black => self.height - 1 - rank,
        }
    }

    /// A square written from White's side, as seen by `side`.
    fn side_square(&self, (file, rank): (u8, u8), side: Side) -> Sq {
        let rank = match side {
            Side::White => rank,
            Side::Black => self.height - 1 - rank,
        };
        rank * self.width + file
    }

    pub fn square_name(&self, sq: Sq) -> String {
        let (f, r) = self.coords(sq);
        format!("{}{}", (b'a' + f as u8) as char, r + 1)
    }

    /// UCI-style name: from, to, and the promotion piece's symbol in lowercase.
    pub fn move_name(&self, m: &Move) -> String {
        let mut s = format!("{}{}", self.square_name(m.from), self.square_name(m.to));
        if let Some(p) = m.promotion {
            s.push(self.pieces[p as usize].symbol.to_ascii_lowercase());
        }
        s
    }

    /// Calls `f` with each square an atom reaches from `from`, and what's on it. Rides
    /// stop after the first occupied square; runs need every square in between empty.
    fn for_each_target(
        &self,
        pos: &Position,
        from: Sq,
        side: Side,
        atom: &Atom,
        mut f: impl FnMut(Sq, Option<(Side, u8)>),
    ) {
        let (fx, fy) = self.coords(from);
        let dx = atom.dx as i32;
        let dy = match side {
            Side::White => atom.dy as i32,
            Side::Black => -(atom.dy as i32),
        };
        let at = |k: i32| self.square(fx + dx * k, fy + dy * k);
        match atom.reach {
            Reach::Leap => {
                if let Some(t) = at(1) {
                    f(t, pos.at(t));
                }
            }
            Reach::Ride { max } => {
                for k in 1..=max as i32 {
                    let Some(t) = at(k) else { break };
                    let cell = pos.at(t);
                    f(t, cell);
                    if cell.is_some() {
                        break;
                    }
                }
            }
            Reach::Run { distance } => {
                let d = distance as i32;
                if (1..d).any(|k| at(k).is_none_or(|t| pos.at(t).is_some())) {
                    return;
                }
                if let Some(t) = at(d) {
                    f(t, pos.at(t));
                }
            }
        }
    }

    fn atom_allowed(&self, atom: &Atom, from: Sq, side: Side) -> bool {
        atom.from_rank
            .is_none_or(|r| self.relative_rank(from, side) == r)
    }

    /// Whether any piece of side `by` could capture on `target`. With explosions, a
    /// capture that would blow up one of `by`'s own royal pieces doesn't count: royal
    /// pieces never capture, and nothing captures next to its own royal piece.
    pub fn is_attacked(&self, pos: &Position, target: Sq, by: Side) -> bool {
        if let Some(ex) = &self.explosions {
            let (tx, ty) = self.coords(target);
            let r = ex.radius as i32;
            let near_royal = (ty - r..=ty + r)
                .flat_map(|y| (tx - r..=tx + r).filter_map(move |x| self.square(x, y)))
                .any(|sq| {
                    matches!(pos.at(sq), Some((s, p)) if s == by
                        && self.pieces[p as usize].royal
                        && !ex.spare.contains(&(p as usize)))
                });
            if near_royal {
                return false;
            }
        }
        let cells = self.width as usize * self.height as usize;
        for from in 0..cells as Sq {
            let Some((side, piece)) = pos.at(from) else {
                continue;
            };
            if side != by || self.explosions.is_some() && self.pieces[piece as usize].royal {
                continue;
            }
            for atom in &self.pieces[piece as usize].atoms {
                if atom.mode == MoveMode::Quiet || !self.atom_allowed(atom, from, by) {
                    continue;
                }
                let mut hit = false;
                self.for_each_target(pos, from, by, atom, |t, _| hit |= t == target);
                if hit {
                    return true;
                }
            }
        }
        false
    }

    fn royal_attacked(&self, pos: &Position, side: Side) -> bool {
        let cells = self.width as usize * self.height as usize;
        (0..cells as Sq).any(|sq| {
            matches!(pos.at(sq), Some((s, p)) if s == side && self.pieces[p as usize].royal)
                && self.is_attacked(pos, sq, side.flip())
        })
    }

    pub fn in_check(&self, pos: &Position) -> bool {
        self.royal_attacked(pos, pos.side)
    }

    #[allow(clippy::too_many_arguments)]
    fn push(
        &self,
        out: &mut Vec<Move>,
        side: Side,
        from: Sq,
        to: Sq,
        piece: u8,
        capture: bool,
        kind: MoveKind,
        passed: Option<Sq>,
    ) {
        let base = Move {
            from,
            to,
            piece,
            promotion: None,
            capture,
            kind,
            passed,
        };
        match &self.pieces[piece as usize].promotion {
            Some((rank, targets)) if self.relative_rank(to, side) == *rank => {
                for &t in targets {
                    out.push(Move {
                        promotion: Some(t as u8),
                        ..base
                    });
                }
            }
            _ => out.push(base),
        }
    }

    /// Moves that follow the movement rules but may leave a royal piece attacked.
    pub fn pseudo_legal_moves(&self, pos: &Position, out: &mut Vec<Move>) {
        let us = pos.side;
        let cells = self.width as usize * self.height as usize;
        for from in 0..cells as Sq {
            let Some((side, piece)) = pos.at(from) else {
                continue;
            };
            if side != us {
                continue;
            }
            for atom in &self.pieces[piece as usize].atoms {
                if !self.atom_allowed(atom, from, us) {
                    continue;
                }
                // A quiet two-square step leaves the square it passed capturable.
                let passed = match atom.reach {
                    Reach::Run { distance: 2 }
                        if self.en_passant && atom.mode == MoveMode::Quiet =>
                    {
                        let (fx, fy) = self.coords(from);
                        let dy = if us == Side::White { atom.dy } else { -atom.dy } as i32;
                        self.square(fx + atom.dx as i32, fy + dy)
                    }
                    _ => None,
                };
                self.for_each_target(pos, from, us, atom, |to, cell| match cell {
                    None if atom.mode != MoveMode::Capture => {
                        self.push(out, us, from, to, piece, false, MoveKind::Normal, passed);
                    }
                    // En passant: a capture-only move onto the passed square, by the same
                    // kind of piece that made the two-square step.
                    None => {
                        if let Some(ep) = pos.ep
                            && ep.square == to
                            && ep.piece == piece
                        {
                            let kind = MoveKind::EnPassant {
                                captured: ep.captured,
                            };
                            self.push(out, us, from, to, piece, true, kind, None);
                        }
                    }
                    Some((s, _)) if s != us && atom.mode != MoveMode::Quiet => {
                        self.push(out, us, from, to, piece, true, MoveKind::Normal, None);
                    }
                    Some(_) => {}
                });
            }
        }
        self.castling_moves(pos, out);
    }

    /// Castling needs the right, the king and rook in place, every square either piece
    /// crosses empty, and the king not in check and not crossing an attacked square.
    fn castling_moves(&self, pos: &Position, out: &mut Vec<Move>) {
        let us = pos.side;
        for (i, c) in self.castles.iter().enumerate() {
            if pos.castling & (1 << (2 * i + us.index())) == 0 {
                continue;
            }
            let [kf, kt, rf, rt] =
                [c.king_from, c.king_to, c.rook_from, c.rook_to].map(|s| self.side_square(s, us));
            let Some((_, king)) = pos
                .at(kf)
                .filter(|&(s, p)| s == us && self.pieces[p as usize].royal)
            else {
                continue;
            };
            if !matches!(pos.at(rf), Some((s, _)) if s == us) {
                continue;
            }
            let span = |a: Sq, b: Sq| {
                let (lo, hi) = (a.min(b), a.max(b));
                lo..=hi
            };
            let blocked = span(kf, kt)
                .chain(span(rf, rt))
                .any(|sq| sq != kf && sq != rf && pos.at(sq).is_some());
            if blocked || span(kf, kt).any(|sq| self.is_attacked(pos, sq, us.flip())) {
                continue;
            }
            out.push(Move {
                from: kf,
                to: kt,
                piece: king,
                promotion: None,
                capture: false,
                kind: MoveKind::Castle { index: i as u8 },
                passed: None,
            });
        }
    }

    /// Whether a win rule other than checkmate or running out of moves has ended the
    /// game: the side to move has lost every piece of a kind it must not lose, or a
    /// piece stands on a square it wins by reaching.
    pub fn game_over(&self, pos: &Position) -> bool {
        let cells = &pos.cells[..self.width as usize * self.height as usize];
        self.wins.iter().any(|rule| match rule {
            WinRule::Capturing(piece) => !cells.contains(&Some((pos.side, *piece as u8))),
            WinRule::Reaching { squares, piece } => {
                [Side::White, Side::Black].iter().any(|&side| {
                    squares
                        .iter()
                        .any(|&s| pos.at(self.side_square(s, side)) == Some((side, *piece as u8)))
                })
            }
            WinRule::Checkmate | WinRule::NoMoves => false,
        })
    }

    /// How the game has ended, or `None` while it goes on. `moves` must be the legal moves
    /// in `pos`. A game whose rules say nothing about a player without moves is a draw.
    pub fn outcome(&self, pos: &Position, moves: &[Move]) -> Option<Outcome> {
        let cells = &pos.cells[..self.width as usize * self.height as usize];
        for rule in &self.wins {
            match rule {
                WinRule::Capturing(piece) if !cells.contains(&Some((pos.side, *piece as u8))) => {
                    return Some(Outcome::Win(pos.side.flip(), WinReason::Captured(*piece)));
                }
                WinRule::Reaching { squares, piece } => {
                    for side in [pos.side.flip(), pos.side] {
                        let there =
                            |&s| pos.at(self.side_square(s, side)) == Some((side, *piece as u8));
                        if squares.iter().any(there) {
                            return Some(Outcome::Win(side, WinReason::Reached(*piece)));
                        }
                    }
                }
                _ => {}
            }
        }
        if !moves.is_empty() {
            return None;
        }
        let checked = self.pieces.iter().any(|p| p.royal) && self.in_check(pos);
        Some(if self.wins.contains(&WinRule::NoMoves) {
            Outcome::Win(pos.side, WinReason::NoMoves)
        } else if checked && self.wins.contains(&WinRule::Checkmate) {
            Outcome::Win(pos.side.flip(), WinReason::Checkmate)
        } else {
            Outcome::Draw(DrawReason::NoMoves)
        })
    }

    /// The moves that leave no royal piece of the mover attacked; none once the game is
    /// over. With forced captures, only the captures, if there are any.
    pub fn legal_moves(&self, pos: &Position) -> Vec<Move> {
        let mut moves = Vec::new();
        if self.game_over(pos) {
            return moves;
        }
        self.pseudo_legal_moves(pos, &mut moves);
        if self.pieces.iter().any(|p| p.royal) {
            moves.retain(|m| self.keeps_royals_safe(pos, m));
        }
        if self.repeats {
            self.merge_repeats(&mut moves);
        }
        if self.forced_captures && moves.iter().any(|m| m.capture) {
            moves.retain(|m| m.capture);
        }
        moves
    }

    /// Lists each move once when two of a piece's moves land on the same square. A move
    /// is its from square, to square, and promotion; when the copies differ, the one that
    /// does more wins: en passant, then castling, then a step that allows en passant.
    pub fn merge_repeats(&self, moves: &mut Vec<Move>) {
        fn rank(m: &Move) -> u8 {
            match m.kind {
                MoveKind::EnPassant { .. } => 3,
                MoveKind::Castle { .. } => 2,
                MoveKind::Normal => m.passed.is_some() as u8,
            }
        }
        let mut kept: Vec<Move> = Vec::with_capacity(moves.len());
        for &m in moves.iter() {
            match kept
                .iter_mut()
                .find(|k| (k.from, k.to, k.promotion) == (m.from, m.to, m.promotion))
            {
                Some(k) if rank(&m) > rank(k) => *k = m,
                Some(_) => {}
                None => kept.push(m),
            }
        }
        *moves = kept;
    }

    /// Whether `m` leaves the mover's royal pieces safe. With explosions, a capture may
    /// not blow up one of the mover's own royal pieces, and one that blows up an enemy
    /// royal piece is always allowed, since it ends the game.
    fn keeps_royals_safe(&self, pos: &Position, m: &Move) -> bool {
        let us = pos.side;
        let next = self.make(pos, m);
        if self.explosions.is_some() && m.capture {
            if self.royal_count(&next, us) < self.royal_count(pos, us) {
                return false;
            }
            if self.royal_count(&next, us.flip()) < self.royal_count(pos, us.flip()) {
                return true;
            }
        }
        !self.royal_attacked(&next, us)
    }

    fn royal_count(&self, pos: &Position, side: Side) -> usize {
        let cells = self.width as usize * self.height as usize;
        pos.cells[..cells]
            .iter()
            .filter(|c| matches!(c, Some((s, p)) if *s == side && self.pieces[*p as usize].royal))
            .count()
    }

    /// The squares a capture on `to` destroys: the capturing piece, and every piece
    /// within the blast radius except the spared kinds.
    fn blast(&self, pos: &Position, to: Sq) -> Vec<Sq> {
        let Some(ex) = &self.explosions else {
            return Vec::new();
        };
        let (cx, cy) = self.coords(to);
        let r = ex.radius as i32;
        let mut out = Vec::new();
        for y in cy - r..=cy + r {
            for x in cx - r..=cx + r {
                let Some(sq) = self.square(x, y) else {
                    continue;
                };
                match pos.at(sq) {
                    Some(_) if sq == to => out.push(sq),
                    Some((_, p)) if !ex.spare.contains(&(p as usize)) => out.push(sq),
                    _ => {}
                }
            }
        }
        out
    }

    /// The position after `m`.
    pub fn make(&self, pos: &Position, m: &Move) -> Position {
        let mut next = *pos;
        let us = pos.side;
        next.cells[m.from as usize] = None;
        match m.kind {
            MoveKind::Normal => {}
            MoveKind::EnPassant { captured } => next.cells[captured as usize] = None,
            MoveKind::Castle { index } => {
                let c = &self.castles[index as usize];
                let (rf, rt) = (
                    self.side_square(c.rook_from, us),
                    self.side_square(c.rook_to, us),
                );
                let rook = next.cells[rf as usize].take();
                next.cells[rt as usize] = rook;
            }
        }
        next.cells[m.to as usize] = Some((us, m.promotion.unwrap_or(m.piece)));
        next.ep = m.passed.map(|square| EnPassant {
            square,
            captured: m.to,
            piece: m.piece,
        });
        let blast = if m.capture {
            self.blast(&next, m.to)
        } else {
            Vec::new()
        };
        for &sq in &blast {
            next.cells[sq as usize] = None;
        }
        // Moving from, capturing on, or blowing up a castling king or rook square ends
        // that right.
        for (i, c) in self.castles.iter().enumerate() {
            for side in [Side::White, Side::Black] {
                let squares = [
                    self.side_square(c.king_from, side),
                    self.side_square(c.rook_from, side),
                ];
                if squares
                    .iter()
                    .any(|sq| *sq == m.from || *sq == m.to || blast.contains(sq))
                {
                    next.castling &= !(1 << (2 * i + side.index()));
                }
            }
        }
        next.side = us.flip();
        next
    }

    pub fn perft(&self, pos: &Position, depth: u32) -> u64 {
        if depth == 0 {
            return 1;
        }
        let moves = self.legal_moves(pos);
        if depth == 1 {
            return moves.len() as u64;
        }
        moves
            .iter()
            .map(|m| self.perft(&self.make(pos, m), depth - 1))
            .sum()
    }

    /// The `setup` position, with every castling right whose king and rook are in place.
    pub fn start_position(&self) -> Position {
        let mut pos = Position {
            cells: [None; CELLS],
            side: Side::White,
            castling: 0,
            ep: None,
        };
        for (sq, cell) in self.setup.iter().enumerate() {
            pos.cells[sq] = cell.map(|(s, p)| (s, p as u8));
        }
        for (i, c) in self.castles.iter().enumerate() {
            for side in [Side::White, Side::Black] {
                let king = pos.at(self.side_square(c.king_from, side));
                let rook = pos.at(self.side_square(c.rook_from, side));
                if matches!(king, Some((s, _)) if s == side)
                    && matches!(rook, Some((s, _)) if s == side)
                {
                    pos.castling |= 1 << (2 * i + side.index());
                }
            }
        }
        pos
    }

    /// Reads a position in FEN, using this game's piece symbols. Castling letters
    /// (K, Q, k, q) pick the castle whose rook is toward the h-side (K) or a-side (Q).
    pub fn position_from_fen(&self, fen: &str) -> Result<Position, String> {
        let fields: Vec<&str> = fen.split_whitespace().collect();
        if fields.len() < 2 {
            return Err("a FEN needs at least the pieces and the side to move".into());
        }
        let (w, h) = (self.width as usize, self.height as usize);
        let mut pos = Position {
            cells: [None; CELLS],
            side: Side::White,
            castling: 0,
            ep: None,
        };

        let ranks: Vec<&str> = fields[0].split('/').collect();
        if ranks.len() != h {
            return Err(format!("expected {h} ranks, found {}", ranks.len()));
        }
        for (i, text) in ranks.iter().enumerate() {
            let rank = h - 1 - i;
            let (mut file, mut run) = (0, 0);
            for c in text.chars() {
                if let Some(d) = c.to_digit(10) {
                    run = run * 10 + d as usize;
                    continue;
                }
                file += std::mem::take(&mut run);
                let piece = self
                    .pieces
                    .iter()
                    .position(|p| p.symbol == c.to_ascii_uppercase())
                    .ok_or_else(|| format!("unknown piece '{c}'"))?;
                if file >= w {
                    return Err(format!("rank {} is too wide", rank + 1));
                }
                let side = if c.is_ascii_uppercase() {
                    Side::White
                } else {
                    Side::Black
                };
                pos.cells[rank * w + file] = Some((side, piece as u8));
                file += 1;
            }
            file += run;
            if file != w {
                return Err(format!(
                    "rank {} is {file} squares wide, expected {w}",
                    rank + 1
                ));
            }
        }

        pos.side = match fields[1] {
            "w" => Side::White,
            "b" => Side::Black,
            other => return Err(format!("bad side to move '{other}'")),
        };

        for c in fields
            .get(2)
            .copied()
            .unwrap_or("-")
            .chars()
            .filter(|&c| c != '-')
        {
            let side = if c.is_ascii_uppercase() {
                Side::White
            } else {
                Side::Black
            };
            let kingside = match c.to_ascii_lowercase() {
                'k' => true,
                'q' => false,
                _ => return Err(format!("unsupported castling letter '{c}'")),
            };
            let index = self
                .castles
                .iter()
                .position(|c| (c.rook_from.0 > c.king_from.0) == kingside)
                .ok_or_else(|| format!("no castling move matches '{c}'"))?;
            pos.castling |= 1 << (2 * index + side.index());
        }

        if let Some(ep) = fields.get(3).filter(|&&f| f != "-") {
            let (file, rank) =
                parse_square(ep).ok_or_else(|| format!("bad en passant square '{ep}'"))?;
            // The pawn that just moved stands one rank past the square, from its side.
            let behind = match pos.side {
                Side::White => rank as i32 - 1,
                Side::Black => rank as i32 + 1,
            };
            let square = self
                .square(file as i32, rank as i32)
                .ok_or("en passant square is off the board")?;
            if let Some(captured) = self.square(file as i32, behind)
                && let Some((side, piece)) = pos.at(captured)
                && side != pos.side
            {
                pos.ep = Some(EnPassant {
                    square,
                    captured,
                    piece,
                });
            }
        }
        Ok(pos)
    }
}
