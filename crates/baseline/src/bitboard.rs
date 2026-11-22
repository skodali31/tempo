//! 64-bit sets of squares, one bit per square (bit 0 = a1).

use crate::types::Square;

pub type Bitboard = u64;

pub const RANK_1: Bitboard = 0xFF;
pub const RANK_3: Bitboard = 0xFF << 16;
pub const RANK_6: Bitboard = 0xFF << 40;
pub const RANK_8: Bitboard = 0xFF << 56;

pub const fn bit(sq: Square) -> Bitboard {
    1 << sq
}

/// Iterates the set squares from lowest to highest.
pub const fn squares(bb: Bitboard) -> Squares {
    Squares(bb)
}

pub struct Squares(Bitboard);

impl Iterator for Squares {
    type Item = Square;

    #[inline]
    fn next(&mut self) -> Option<Square> {
        if self.0 == 0 {
            return None;
        }
        let sq = self.0.trailing_zeros() as Square;
        self.0 &= self.0 - 1;
        Some(sq)
    }
}
