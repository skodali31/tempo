//! Colors, pieces, squares, and the packed move type.

use std::fmt;

/// A square index: a1 = 0, b1 = 1, ..., h8 = 63.
pub type Square = u8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Color {
    White,
    Black,
}

impl Color {
    pub const fn flip(self) -> Color {
        match self {
            Color::White => Color::Black,
            Color::Black => Color::White,
        }
    }

    pub const fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Piece {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}

impl Piece {
    pub const ALL: [Piece; 6] = [
        Piece::Pawn,
        Piece::Knight,
        Piece::Bishop,
        Piece::Rook,
        Piece::Queen,
        Piece::King,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }

    /// Parses a FEN piece letter: uppercase is White, lowercase is Black.
    pub fn from_char(c: char) -> Option<(Color, Piece)> {
        let color = if c.is_ascii_uppercase() {
            Color::White
        } else {
            Color::Black
        };
        let piece = match c.to_ascii_lowercase() {
            'p' => Piece::Pawn,
            'n' => Piece::Knight,
            'b' => Piece::Bishop,
            'r' => Piece::Rook,
            'q' => Piece::Queen,
            'k' => Piece::King,
            _ => return None,
        };
        Some((color, piece))
    }

    pub fn to_char(self, color: Color) -> char {
        let c = b"pnbrqk"[self.index()] as char;
        match color {
            Color::White => c.to_ascii_uppercase(),
            Color::Black => c,
        }
    }
}

pub const fn square(file: u8, rank: u8) -> Square {
    rank * 8 + file
}

pub fn square_name(sq: Square) -> String {
    format!("{}{}", (b'a' + sq % 8) as char, sq / 8 + 1)
}

pub fn parse_square(s: &str) -> Option<Square> {
    match s.as_bytes() {
        &[f @ b'a'..=b'h', r @ b'1'..=b'8'] => Some(square(f - b'a', r - b'1')),
        _ => None,
    }
}

/// A move packed into 16 bits: from (6), to (6), flag (4).
///
/// Flags follow the common layout where bit 2 marks a capture and bit 3 a promotion, so
/// `is_capture` and `is_promotion` are single bit tests.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Move(u16);

impl Move {
    pub const QUIET: u16 = 0;
    pub const DOUBLE_PUSH: u16 = 1;
    pub const KING_CASTLE: u16 = 2;
    pub const QUEEN_CASTLE: u16 = 3;
    pub const CAPTURE: u16 = 4;
    pub const EN_PASSANT: u16 = 5;
    /// Add 0..=3 for knight, bishop, rook, queen.
    pub const PROMOTION: u16 = 8;
    /// Add 0..=3 for knight, bishop, rook, queen.
    pub const PROMOTION_CAPTURE: u16 = 12;

    pub const NULL: Move = Move(0);

    const PROMOTION_PIECES: [Piece; 4] = [Piece::Knight, Piece::Bishop, Piece::Rook, Piece::Queen];

    pub const fn new(from: Square, to: Square, flag: u16) -> Move {
        Move(from as u16 | (to as u16) << 6 | flag << 12)
    }

    pub const fn from(self) -> Square {
        (self.0 & 63) as Square
    }

    pub const fn to(self) -> Square {
        ((self.0 >> 6) & 63) as Square
    }

    pub const fn flag(self) -> u16 {
        self.0 >> 12
    }

    pub const fn is_capture(self) -> bool {
        self.flag() & 4 != 0
    }

    pub const fn is_promotion(self) -> bool {
        self.flag() & 8 != 0
    }

    pub const fn is_castle(self) -> bool {
        matches!(self.flag(), Move::KING_CASTLE | Move::QUEEN_CASTLE)
    }

    pub const fn promotion(self) -> Option<Piece> {
        if self.is_promotion() {
            Some(Move::PROMOTION_PIECES[(self.flag() & 3) as usize])
        } else {
            None
        }
    }
}

/// UCI notation, such as `e2e4` or `e7e8q`.
impl fmt::Display for Move {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", square_name(self.from()), square_name(self.to()))?;
        if let Some(p) = self.promotion() {
            write!(f, "{}", p.to_char(Color::Black))?;
        }
        Ok(())
    }
}

impl fmt::Debug for Move {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_packing_round_trips() {
        let m = Move::new(12, 28, Move::DOUBLE_PUSH);
        assert_eq!((m.from(), m.to(), m.flag()), (12, 28, Move::DOUBLE_PUSH));
        assert!(!m.is_capture() && !m.is_promotion());
        assert_eq!(m.to_string(), "e2e4");

        let p = Move::new(52, 61, Move::PROMOTION_CAPTURE + 3);
        assert!(p.is_capture() && p.is_promotion());
        assert_eq!(p.promotion(), Some(Piece::Queen));
        assert_eq!(p.to_string(), "e7f8q");

        assert!(Move::new(0, 0, Move::EN_PASSANT).is_capture());
        assert!(!Move::new(0, 0, Move::PROMOTION).is_capture());
    }

    #[test]
    fn squares_parse_and_print() {
        assert_eq!(parse_square("a1"), Some(0));
        assert_eq!(parse_square("h8"), Some(63));
        assert_eq!(parse_square("e4"), Some(28));
        assert_eq!(parse_square("i1"), None);
        assert_eq!(parse_square("a9"), None);
        assert_eq!(square_name(28), "e4");
    }
}
