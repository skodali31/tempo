//! Board state, FEN, attack detection, and make/unmake.

use std::fmt;

use crate::attacks::{KING_ATTACKS, KNIGHT_ATTACKS, PAWN_ATTACKS, bishop_attacks, rook_attacks};
use crate::bitboard::{Bitboard, bit};
use crate::types::{Color, Move, Piece, Square, parse_square, square, square_name};

pub const WHITE_KINGSIDE: u8 = 1;
pub const WHITE_QUEENSIDE: u8 = 2;
pub const BLACK_KINGSIDE: u8 = 4;
pub const BLACK_QUEENSIDE: u8 = 8;

/// Castling rights kept when a move touches each square (from or to). Moving a king or
/// rook, or capturing a rook on its home square, clears the matching rights.
const CASTLE_MASK: [u8; 64] = {
    let mut m = [15; 64];
    m[0] = 15 & !WHITE_QUEENSIDE;
    m[7] = 15 & !WHITE_KINGSIDE;
    m[4] = 15 & !(WHITE_KINGSIDE | WHITE_QUEENSIDE);
    m[56] = 15 & !BLACK_QUEENSIDE;
    m[63] = 15 & !BLACK_KINGSIDE;
    m[60] = 15 & !(BLACK_KINGSIDE | BLACK_QUEENSIDE);
    m
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Position {
    pieces: [[Bitboard; 6]; 2],
    occupied: [Bitboard; 2],
    /// Mailbox copy of `pieces` for constant-time "what is on this square".
    board: [Option<(Color, Piece)>; 64],
    side: Color,
    castling: u8,
    ep: Option<Square>,
    halfmove: u32,
    fullmove: u32,
}

/// What `make_move` can't recompute when undoing a move.
#[derive(Clone, Copy, Debug)]
pub struct Undo {
    captured: Option<Piece>,
    castling: u8,
    ep: Option<Square>,
    halfmove: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FenError(pub String);

impl fmt::Display for FenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for FenError {}

fn fen_err<T>(msg: impl Into<String>) -> Result<T, FenError> {
    Err(FenError(msg.into()))
}

impl Position {
    pub const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

    pub fn startpos() -> Position {
        Position::from_fen(Position::START_FEN).expect("start FEN is valid")
    }

    fn empty() -> Position {
        Position {
            pieces: [[0; 6]; 2],
            occupied: [0; 2],
            board: [None; 64],
            side: Color::White,
            castling: 0,
            ep: None,
            halfmove: 0,
            fullmove: 1,
        }
    }

    #[inline]
    fn put(&mut self, color: Color, piece: Piece, sq: Square) {
        let b = bit(sq);
        self.pieces[color.index()][piece.index()] |= b;
        self.occupied[color.index()] |= b;
        self.board[sq as usize] = Some((color, piece));
    }

    #[inline]
    fn remove(&mut self, color: Color, piece: Piece, sq: Square) {
        let b = bit(sq);
        self.pieces[color.index()][piece.index()] ^= b;
        self.occupied[color.index()] ^= b;
        self.board[sq as usize] = None;
    }

    pub fn side_to_move(&self) -> Color {
        self.side
    }

    pub fn castling_rights(&self) -> u8 {
        self.castling
    }

    pub fn en_passant(&self) -> Option<Square> {
        self.ep
    }

    pub fn piece_at(&self, sq: Square) -> Option<(Color, Piece)> {
        self.board[sq as usize]
    }

    #[inline]
    pub fn pieces(&self, color: Color, piece: Piece) -> Bitboard {
        self.pieces[color.index()][piece.index()]
    }

    #[inline]
    pub fn occupied_by(&self, color: Color) -> Bitboard {
        self.occupied[color.index()]
    }

    #[inline]
    pub fn occupied(&self) -> Bitboard {
        self.occupied[0] | self.occupied[1]
    }

    #[inline]
    pub fn king_square(&self, color: Color) -> Square {
        self.pieces(color, Piece::King).trailing_zeros() as Square
    }

    /// Whether any piece of color `by` attacks `sq`.
    pub fn is_attacked(&self, sq: Square, by: Color) -> bool {
        let s = sq as usize;
        let p = &self.pieces[by.index()];
        // A pawn of `by` attacks sq if it stands where a pawn of the other color on sq
        // would attack.
        if PAWN_ATTACKS[by.flip().index()][s] & p[Piece::Pawn.index()] != 0
            || KNIGHT_ATTACKS[s] & p[Piece::Knight.index()] != 0
            || KING_ATTACKS[s] & p[Piece::King.index()] != 0
        {
            return true;
        }
        let occupied = self.occupied();
        let queens = p[Piece::Queen.index()];
        let diagonal = p[Piece::Bishop.index()] | queens;
        let straight = p[Piece::Rook.index()] | queens;
        (diagonal != 0 && bishop_attacks(sq, occupied) & diagonal != 0)
            || (straight != 0 && rook_attacks(sq, occupied) & straight != 0)
    }

    pub fn in_check(&self) -> bool {
        self.is_attacked(self.king_square(self.side), self.side.flip())
    }

    /// Plays a pseudo-legal move. The caller checks legality (own king not attacked).
    pub fn make_move(&mut self, m: Move) -> Undo {
        let us = self.side;
        let them = us.flip();
        let (from, to, flag) = (m.from(), m.to(), m.flag());
        let (_, piece) = self.board[from as usize].expect("make_move: empty from-square");
        let mut undo = Undo {
            captured: None,
            castling: self.castling,
            ep: self.ep,
            halfmove: self.halfmove,
        };

        if flag == Move::EN_PASSANT {
            // The captured pawn is one rank behind `to`; flipping bit 3 moves one rank.
            self.remove(them, Piece::Pawn, to ^ 8);
            undo.captured = Some(Piece::Pawn);
        } else if m.is_capture() {
            let (_, captured) = self.board[to as usize].expect("make_move: empty capture target");
            self.remove(them, captured, to);
            undo.captured = Some(captured);
        }

        self.remove(us, piece, from);
        self.put(us, m.promotion().unwrap_or(piece), to);

        match flag {
            Move::KING_CASTLE => {
                self.remove(us, Piece::Rook, to + 1);
                self.put(us, Piece::Rook, to - 1);
            }
            Move::QUEEN_CASTLE => {
                self.remove(us, Piece::Rook, to - 2);
                self.put(us, Piece::Rook, to + 1);
            }
            _ => {}
        }

        self.ep = (flag == Move::DOUBLE_PUSH).then(|| (from + to) / 2);
        self.castling &= CASTLE_MASK[from as usize] & CASTLE_MASK[to as usize];
        self.halfmove = if piece == Piece::Pawn || undo.captured.is_some() {
            0
        } else {
            self.halfmove + 1
        };
        if us == Color::Black {
            self.fullmove += 1;
        }
        self.side = them;
        undo
    }

    /// Reverses `make_move(m)`, given the `Undo` it returned.
    pub fn unmake_move(&mut self, m: Move, undo: Undo) {
        let them = self.side;
        let us = them.flip();
        self.side = us;
        let (from, to, flag) = (m.from(), m.to(), m.flag());
        let (_, moved) = self.board[to as usize].expect("unmake_move: empty to-square");

        self.remove(us, moved, to);
        self.put(us, if m.is_promotion() { Piece::Pawn } else { moved }, from);

        match flag {
            Move::KING_CASTLE => {
                self.remove(us, Piece::Rook, to - 1);
                self.put(us, Piece::Rook, to + 1);
            }
            Move::QUEEN_CASTLE => {
                self.remove(us, Piece::Rook, to + 1);
                self.put(us, Piece::Rook, to - 2);
            }
            _ => {}
        }

        if flag == Move::EN_PASSANT {
            self.put(them, Piece::Pawn, to ^ 8);
        } else if let Some(captured) = undo.captured {
            self.put(them, captured, to);
        }

        self.castling = undo.castling;
        self.ep = undo.ep;
        self.halfmove = undo.halfmove;
        if us == Color::Black {
            self.fullmove -= 1;
        }
    }

    /// The same position with ranks flipped and colors swapped. Every perft count must
    /// match the original's, which makes a cheap property test.
    pub fn mirror(&self) -> Position {
        let mut out = Position::empty();
        for sq in 0..64u8 {
            if let Some((c, p)) = self.board[sq as usize] {
                out.put(c.flip(), p, sq ^ 56);
            }
        }
        out.side = self.side.flip();
        out.castling = (self.castling & 3) << 2 | self.castling >> 2;
        out.ep = self.ep.map(|sq| sq ^ 56);
        out.halfmove = self.halfmove;
        out.fullmove = self.fullmove;
        out
    }

    pub fn from_fen(fen: &str) -> Result<Position, FenError> {
        let fields: Vec<&str> = fen.split_whitespace().collect();
        if !(4..=6).contains(&fields.len()) {
            return fen_err(format!("expected 4 to 6 fields, found {}", fields.len()));
        }
        let mut pos = Position::empty();

        let ranks: Vec<&str> = fields[0].split('/').collect();
        if ranks.len() != 8 {
            return fen_err(format!("expected 8 ranks, found {}", ranks.len()));
        }
        for (i, rank_str) in ranks.iter().enumerate() {
            let rank = 7 - i as u8;
            let mut file = 0u8;
            for ch in rank_str.chars() {
                if let Some(d) = ch.to_digit(10) {
                    if !(1..=8).contains(&d) {
                        return fen_err(format!("bad empty-square count '{ch}'"));
                    }
                    file += d as u8;
                } else {
                    let Some((color, piece)) = Piece::from_char(ch) else {
                        return fen_err(format!("unknown piece '{ch}'"));
                    };
                    if file >= 8 {
                        return fen_err(format!("rank {} has more than 8 squares", rank + 1));
                    }
                    if piece == Piece::Pawn && (rank == 0 || rank == 7) {
                        return fen_err(format!("pawn on rank {}", rank + 1));
                    }
                    pos.put(color, piece, square(file, rank));
                    file += 1;
                }
                if file > 8 {
                    return fen_err(format!("rank {} has more than 8 squares", rank + 1));
                }
            }
            if file != 8 {
                return fen_err(format!("rank {} has {file} squares, expected 8", rank + 1));
            }
        }
        for color in [Color::White, Color::Black] {
            let kings = pos.pieces(color, Piece::King).count_ones();
            if kings != 1 {
                return fen_err(format!("{color:?} has {kings} kings, expected 1"));
            }
        }

        pos.side = match fields[1] {
            "w" => Color::White,
            "b" => Color::Black,
            other => return fen_err(format!("side to move must be 'w' or 'b', found '{other}'")),
        };

        if fields[2] != "-" {
            for ch in fields[2].chars() {
                let (right, king, rook, color) = match ch {
                    'K' => (WHITE_KINGSIDE, 4, 7, Color::White),
                    'Q' => (WHITE_QUEENSIDE, 4, 0, Color::White),
                    'k' => (BLACK_KINGSIDE, 60, 63, Color::Black),
                    'q' => (BLACK_QUEENSIDE, 60, 56, Color::Black),
                    _ => return fen_err(format!("bad castling character '{ch}'")),
                };
                if pos.piece_at(king) != Some((color, Piece::King))
                    || pos.piece_at(rook) != Some((color, Piece::Rook))
                {
                    return fen_err(format!(
                        "castling right '{ch}' needs the king and rook on their home squares"
                    ));
                }
                pos.castling |= right;
            }
        }

        if fields[3] != "-" {
            let Some(sq) = parse_square(fields[3]) else {
                return fen_err(format!("bad en passant square '{}'", fields[3]));
            };
            let expected_rank = if pos.side == Color::White { 5 } else { 2 };
            if sq / 8 != expected_rank {
                return fen_err(format!(
                    "en passant square {} is on the wrong rank",
                    fields[3]
                ));
            }
            pos.ep = Some(sq);
        }

        let number = |i: usize, default: u32, name: &str| -> Result<u32, FenError> {
            match fields.get(i) {
                None => Ok(default),
                Some(s) => s.parse().map_err(|_| FenError(format!("bad {name} '{s}'"))),
            }
        };
        pos.halfmove = number(4, 0, "halfmove clock")?;
        pos.fullmove = number(5, 1, "fullmove number")?;

        let waiting = pos.side.flip();
        if pos.is_attacked(pos.king_square(waiting), pos.side) {
            return fen_err("the side not to move is in check");
        }
        Ok(pos)
    }

    pub fn to_fen(&self) -> String {
        let mut fen = String::new();
        for rank in (0..8).rev() {
            let mut empty = 0;
            for file in 0..8 {
                match self.board[square(file, rank) as usize] {
                    None => empty += 1,
                    Some((c, p)) => {
                        if empty > 0 {
                            fen.push_str(&empty.to_string());
                            empty = 0;
                        }
                        fen.push(p.to_char(c));
                    }
                }
            }
            if empty > 0 {
                fen.push_str(&empty.to_string());
            }
            if rank > 0 {
                fen.push('/');
            }
        }
        fen.push_str(if self.side == Color::White {
            " w "
        } else {
            " b "
        });
        if self.castling == 0 {
            fen.push('-');
        }
        for (right, ch) in [
            (WHITE_KINGSIDE, 'K'),
            (WHITE_QUEENSIDE, 'Q'),
            (BLACK_KINGSIDE, 'k'),
            (BLACK_QUEENSIDE, 'q'),
        ] {
            if self.castling & right != 0 {
                fen.push(ch);
            }
        }
        let ep = self.ep.map_or_else(|| "-".to_string(), square_name);
        fen.push_str(&format!(" {ep} {} {}", self.halfmove, self.fullmove));
        fen
    }
}

impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for rank in (0..8).rev() {
            write!(f, "{} ", rank + 1)?;
            for file in 0..8 {
                let c = self.board[square(file, rank) as usize].map_or('.', |(c, p)| p.to_char(c));
                write!(f, " {c}")?;
            }
            writeln!(f)?;
        }
        writeln!(f, "   a b c d e f g h")?;
        write!(f, "{}", self.to_fen())
    }
}
