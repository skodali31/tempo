//! Hand-written standard chess move generator (Weekend 1).
//!
//! This crate is the speed target Tempo's generated code is measured against, and a second
//! oracle next to Fairy-Stockfish: bitboards, legal move generation, make/unmake, and perft.

pub mod attacks;
pub mod bitboard;
pub mod movegen;
pub mod perft;
pub mod position;
pub mod reference;
pub mod types;

pub use movegen::MoveList;
pub use position::{FenError, Position, Undo};
pub use types::{Color, Move, Piece, Square};
