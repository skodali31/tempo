//! Move generation: pseudo-legal moves from bitboards, then a legality filter.
//!
//! The filter plays each move and rejects it if the mover's king is attacked. Generating
//! only legal moves up front (with pin and check masks) is faster; this version is the
//! simple, obviously-correct starting point.

use std::ops::Deref;

use crate::attacks::{KING_ATTACKS, KNIGHT_ATTACKS, PAWN_ATTACKS, bishop_attacks, rook_attacks};
use crate::bitboard::{Bitboard, RANK_1, RANK_3, RANK_6, RANK_8, bit, squares};
use crate::position::{BLACK_KINGSIDE, BLACK_QUEENSIDE, Position, WHITE_KINGSIDE, WHITE_QUEENSIDE};
use crate::types::{Color, Move, Piece, Square};

/// A fixed-capacity move list (no allocation). 218 is the most legal moves known in
/// any chess position, so 256 is enough even for pseudo-legal moves.
#[derive(Clone)]
pub struct MoveList {
    moves: [Move; 256],
    len: usize,
}

impl MoveList {
    pub fn new() -> MoveList {
        MoveList {
            moves: [Move::NULL; 256],
            len: 0,
        }
    }

    #[inline]
    pub fn push(&mut self, m: Move) {
        self.moves[self.len] = m;
        self.len += 1;
    }
}

impl Default for MoveList {
    fn default() -> Self {
        MoveList::new()
    }
}

impl Deref for MoveList {
    type Target = [Move];

    fn deref(&self) -> &[Move] {
        &self.moves[..self.len]
    }
}

#[inline]
fn push_targets(list: &mut MoveList, from: Square, targets: Bitboard, enemies: Bitboard) {
    for to in squares(targets) {
        let flag = if bit(to) & enemies != 0 {
            Move::CAPTURE
        } else {
            Move::QUIET
        };
        list.push(Move::new(from, to, flag));
    }
}

#[inline]
fn push_promotions(list: &mut MoveList, from: Square, to: Square, base: u16) {
    for k in 0..4 {
        list.push(Move::new(from, to, base + k));
    }
}

impl Position {
    /// Moves that follow piece movement rules but may leave the mover's king in check.
    pub fn pseudo_legal_moves(&self, list: &mut MoveList) {
        self.pawn_moves(list);
        self.piece_moves(list);
        self.castling_moves(list);
    }

    /// All legal moves. Takes `&mut self` because it plays each candidate to test it, but
    /// the position is unchanged afterwards.
    pub fn legal_moves(&mut self) -> MoveList {
        let mut pseudo = MoveList::new();
        self.pseudo_legal_moves(&mut pseudo);
        let us = self.side_to_move();
        let mut legal = MoveList::new();
        for &m in pseudo.iter() {
            let undo = self.make_move(m);
            if !self.is_attacked(self.king_square(us), us.flip()) {
                legal.push(m);
            }
            self.unmake_move(m, undo);
        }
        legal
    }

    fn pawn_moves(&self, list: &mut MoveList) {
        let us = self.side_to_move();
        let them = us.flip();
        let pawns = self.pieces(us, Piece::Pawn);
        let empty = !self.occupied();
        let enemies = self.occupied_by(them);

        // `back` is how far to step from a target square back to the pawn.
        let (single, double, back, promo_rank) = match us {
            Color::White => {
                let single = (pawns << 8) & empty;
                (single, ((single & RANK_3) << 8) & empty, 8i8, RANK_8)
            }
            Color::Black => {
                let single = (pawns >> 8) & empty;
                (single, ((single & RANK_6) >> 8) & empty, -8i8, RANK_1)
            }
        };
        let source = |to: Square, steps: i8| (to as i8 - back * steps) as Square;

        for to in squares(single & !promo_rank) {
            list.push(Move::new(source(to, 1), to, Move::QUIET));
        }
        for to in squares(single & promo_rank) {
            push_promotions(list, source(to, 1), to, Move::PROMOTION);
        }
        for to in squares(double) {
            list.push(Move::new(source(to, 2), to, Move::DOUBLE_PUSH));
        }

        for from in squares(pawns) {
            let targets = PAWN_ATTACKS[us.index()][from as usize] & enemies;
            for to in squares(targets) {
                if bit(to) & promo_rank != 0 {
                    push_promotions(list, from, to, Move::PROMOTION_CAPTURE);
                } else {
                    list.push(Move::new(from, to, Move::CAPTURE));
                }
            }
        }

        if let Some(ep) = self.en_passant() {
            // Our pawns that attack the en passant square stand where an enemy pawn on
            // that square would attack.
            for from in squares(PAWN_ATTACKS[them.index()][ep as usize] & pawns) {
                list.push(Move::new(from, ep, Move::EN_PASSANT));
            }
        }
    }

    fn piece_moves(&self, list: &mut MoveList) {
        let us = self.side_to_move();
        let own = self.occupied_by(us);
        let enemies = self.occupied_by(us.flip());
        let occupied = self.occupied();

        for from in squares(self.pieces(us, Piece::Knight)) {
            push_targets(list, from, KNIGHT_ATTACKS[from as usize] & !own, enemies);
        }
        for from in squares(self.pieces(us, Piece::Bishop)) {
            push_targets(list, from, bishop_attacks(from, occupied) & !own, enemies);
        }
        for from in squares(self.pieces(us, Piece::Rook)) {
            push_targets(list, from, rook_attacks(from, occupied) & !own, enemies);
        }
        for from in squares(self.pieces(us, Piece::Queen)) {
            let attacks = bishop_attacks(from, occupied) | rook_attacks(from, occupied);
            push_targets(list, from, attacks & !own, enemies);
        }
        let king = self.king_square(us);
        push_targets(list, king, KING_ATTACKS[king as usize] & !own, enemies);
    }

    /// Castling needs the right, empty squares between king and rook, and a king that is
    /// not in check and doesn't pass through an attacked square. The landing square is
    /// checked again by the legality filter.
    fn castling_moves(&self, list: &mut MoveList) {
        let us = self.side_to_move();
        let them = us.flip();
        let (kingside, queenside, base) = match us {
            Color::White => (WHITE_KINGSIDE, WHITE_QUEENSIDE, 0),
            Color::Black => (BLACK_KINGSIDE, BLACK_QUEENSIDE, 56),
        };
        let rights = self.castling_rights();
        if rights & (kingside | queenside) == 0 {
            return;
        }
        let king = base + 4;
        if self.is_attacked(king, them) {
            return;
        }
        let occupied = self.occupied();
        if rights & kingside != 0
            && occupied & (bit(base + 5) | bit(base + 6)) == 0
            && !self.is_attacked(base + 5, them)
        {
            list.push(Move::new(king, base + 6, Move::KING_CASTLE));
        }
        if rights & queenside != 0
            && occupied & (bit(base + 1) | bit(base + 2) | bit(base + 3)) == 0
            && !self.is_attacked(base + 3, them)
        {
            list.push(Move::new(king, base + 2, Move::QUEEN_CASTLE));
        }
    }

    /// The legal move written in UCI notation (`e2e4`, `e7e8q`), if there is one.
    pub fn parse_uci_move(&mut self, uci: &str) -> Option<Move> {
        self.legal_moves()
            .iter()
            .copied()
            .find(|m| m.to_string() == uci)
    }
}
