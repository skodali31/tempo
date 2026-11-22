//! Perft: count the leaf nodes of the legal move tree to a fixed depth.
//!
//! Comparing the counts with published values tests move generation exhaustively,
//! including rare cases like en passant discovered checks and promotion captures.
//! At depth 1 it returns the length of the legal move list without playing the moves
//! ("bulk counting"); the speed numbers in the README use this.

use crate::position::Position;
use crate::types::Move;

impl Position {
    pub fn perft(&mut self, depth: u32) -> u64 {
        if depth == 0 {
            return 1;
        }
        let moves = self.legal_moves();
        if depth == 1 {
            return moves.len() as u64;
        }
        let mut nodes = 0;
        for &m in moves.iter() {
            let undo = self.make_move(m);
            nodes += self.perft(depth - 1);
            self.unmake_move(m, undo);
        }
        nodes
    }

    /// Perft split by first move, for finding which move a count mismatch comes from.
    pub fn divide(&mut self, depth: u32) -> Vec<(Move, u64)> {
        assert!(depth >= 1, "divide needs depth >= 1");
        let moves = self.legal_moves();
        moves
            .iter()
            .map(|&m| {
                let undo = self.make_move(m);
                let nodes = self.perft(depth - 1);
                self.unmake_move(m, undo);
                (m, nodes)
            })
            .collect()
    }
}
