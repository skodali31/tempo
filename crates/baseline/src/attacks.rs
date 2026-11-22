//! Attack tables, built at compile time.
//!
//! Knights, kings, and pawns use one lookup per square. Sliding pieces use precomputed rays:
//! walk a ray until the first blocker, which is the lowest set bit for rays that increase
//! the square index and the highest for rays that decrease it. Magic bitboards would be
//! faster; rays are simpler to get right first.

use crate::bitboard::Bitboard;
use crate::types::Square;

/// True if `file` and `rank` are both in 0..8 (negative values have high bits set).
const fn on_board(file: i8, rank: i8) -> bool {
    (file | rank) & !7 == 0
}

const fn leaper_table(deltas: &[(i8, i8)]) -> [Bitboard; 64] {
    let mut table = [0; 64];
    let mut sq = 0;
    while sq < 64 {
        let mut i = 0;
        while i < deltas.len() {
            let (df, dr) = deltas[i];
            let (f, r) = ((sq % 8) as i8 + df, (sq / 8) as i8 + dr);
            if on_board(f, r) {
                table[sq] |= 1 << (r * 8 + f) as u32;
            }
            i += 1;
        }
        sq += 1;
    }
    table
}

pub const KNIGHT_ATTACKS: [Bitboard; 64] = leaper_table(&[
    (1, 2),
    (2, 1),
    (2, -1),
    (1, -2),
    (-1, -2),
    (-2, -1),
    (-2, 1),
    (-1, 2),
]);

pub const KING_ATTACKS: [Bitboard; 64] = leaper_table(&[
    (0, 1),
    (1, 1),
    (1, 0),
    (1, -1),
    (0, -1),
    (-1, -1),
    (-1, 0),
    (-1, 1),
]);

/// Squares a pawn of each color attacks from each square, indexed by `Color::index`.
pub const PAWN_ATTACKS: [[Bitboard; 64]; 2] = [
    leaper_table(&[(-1, 1), (1, 1)]),
    leaper_table(&[(-1, -1), (1, -1)]),
];

/// N, NE, E, SE, S, SW, W, NW as (file, rank) steps.
const DIRECTIONS: [(i8, i8); 8] = [
    (0, 1),
    (1, 1),
    (1, 0),
    (1, -1),
    (0, -1),
    (-1, -1),
    (-1, 0),
    (-1, 1),
];

const fn ray_table() -> [[Bitboard; 64]; 8] {
    let mut table = [[0; 64]; 8];
    let mut d = 0;
    while d < 8 {
        let (df, dr) = DIRECTIONS[d];
        let mut sq = 0;
        while sq < 64 {
            let (mut f, mut r) = ((sq % 8) as i8 + df, (sq / 8) as i8 + dr);
            while on_board(f, r) {
                table[d][sq] |= 1 << (r * 8 + f) as u32;
                f += df;
                r += dr;
            }
            sq += 1;
        }
        d += 1;
    }
    table
}

/// Every square from (not including) a square to the board edge, per direction.
pub const RAYS: [[Bitboard; 64]; 8] = ray_table();

#[inline]
fn ray_attacks(dir: usize, sq: Square, occupied: Bitboard) -> Bitboard {
    let ray = RAYS[dir][sq as usize];
    let blockers = ray & occupied;
    if blockers == 0 {
        return ray;
    }
    // N, NE, E, NW increase the square index; the others decrease it.
    let first = if matches!(dir, 0 | 1 | 2 | 7) {
        blockers.trailing_zeros()
    } else {
        63 - blockers.leading_zeros()
    };
    ray ^ RAYS[dir][first as usize]
}

#[inline]
pub fn bishop_attacks(sq: Square, occupied: Bitboard) -> Bitboard {
    ray_attacks(1, sq, occupied)
        | ray_attacks(3, sq, occupied)
        | ray_attacks(5, sq, occupied)
        | ray_attacks(7, sq, occupied)
}

#[inline]
pub fn rook_attacks(sq: Square, occupied: Bitboard) -> Bitboard {
    ray_attacks(0, sq, occupied)
        | ray_attacks(2, sq, occupied)
        | ray_attacks(4, sq, occupied)
        | ray_attacks(6, sq, occupied)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bitboard::bit;
    use crate::types::parse_square;

    fn sq(name: &str) -> Square {
        parse_square(name).unwrap()
    }

    #[test]
    fn leaper_counts() {
        assert_eq!(
            KNIGHT_ATTACKS[sq("a1") as usize],
            bit(sq("b3")) | bit(sq("c2"))
        );
        assert_eq!(KNIGHT_ATTACKS[sq("d4") as usize].count_ones(), 8);
        assert_eq!(KING_ATTACKS[sq("h8") as usize].count_ones(), 3);
        assert_eq!(KING_ATTACKS[sq("e4") as usize].count_ones(), 8);
        assert_eq!(PAWN_ATTACKS[0][sq("a2") as usize], bit(sq("b3")));
        assert_eq!(
            PAWN_ATTACKS[1][sq("e7") as usize],
            bit(sq("d6")) | bit(sq("f6"))
        );
    }

    #[test]
    fn sliders_on_empty_board() {
        assert_eq!(rook_attacks(sq("a1"), 0).count_ones(), 14);
        assert_eq!(bishop_attacks(sq("d4"), 0).count_ones(), 13);
        assert_eq!(bishop_attacks(sq("a1"), 0).count_ones(), 7);
    }

    #[test]
    fn sliders_stop_at_first_blocker_inclusive() {
        let blockers = bit(sq("d6")) | bit(sq("d2")) | bit(sq("b4")) | bit(sq("g4"));
        let expected = ["d5", "d6", "d3", "d2", "c4", "b4", "e4", "f4", "g4"]
            .iter()
            .fold(0, |acc, s| acc | bit(sq(s)));
        assert_eq!(rook_attacks(sq("d4"), blockers), expected);

        let blockers = bit(sq("f6")) | bit(sq("b2"));
        let attacks = bishop_attacks(sq("d4"), blockers);
        assert_ne!(attacks & bit(sq("f6")), 0);
        assert_eq!(attacks & bit(sq("g7")), 0);
        assert_ne!(attacks & bit(sq("b2")), 0);
        assert_eq!(attacks & bit(sq("a1")), 0);
    }
}
