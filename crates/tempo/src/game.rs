//! A game in progress: the positions so far and the draws that depend on them.
//!
//! A [`Position`] only knows the board as it is now, which is all that move generation
//! and counting need. Two draws need the past as well: repetition (has this position
//! come up three times?) and the fifty-move rule (how long since the last capture?).
//! [`Game`] keeps that history alongside the positions.

use crate::ast::DrawDef;
use crate::interp::{DrawReason, Move, MoveKind, Outcome, Position};
use crate::ir::Program;

/// Moves by both players, so fifty each, without a capture or a promoting piece moving.
const FIFTY_MOVES: u32 = 100;

#[derive(Clone, Debug)]
pub struct Game {
    /// The start position, then the position after each move in `played`.
    positions: Vec<Position>,
    played: Vec<Move>,
    /// For each position, the moves since the last capture or promoting piece's move.
    clocks: Vec<u32>,
    /// Legal moves in the current position; none once the game is over.
    moves: Vec<Move>,
    outcome: Option<Outcome>,
}

impl Game {
    pub fn new(program: &Program, start: Position) -> Game {
        let mut game = Game {
            positions: vec![start],
            played: Vec::new(),
            clocks: vec![0],
            moves: Vec::new(),
            outcome: None,
        };
        game.settle(program);
        game
    }

    pub fn position(&self) -> &Position {
        self.positions
            .last()
            .expect("there is always a start position")
    }

    /// The position the game started from.
    pub fn start(&self) -> &Position {
        &self.positions[0]
    }

    /// The positions since the last capture or promoting piece's move, ending with the
    /// current one: the only ones that can still come back.
    pub fn recent_positions(&self) -> &[Position] {
        let clock = self.clock() as usize;
        &self.positions[self.positions.len() - 1 - clock..]
    }

    pub fn moves(&self) -> &[Move] {
        &self.moves
    }

    pub fn played(&self) -> &[Move] {
        &self.played
    }

    pub fn outcome(&self) -> Option<Outcome> {
        self.outcome
    }

    /// Plays `m`, which must be one of [`Game::moves`].
    pub fn play(&mut self, program: &Program, m: Move) {
        let next = program.make(self.position(), &m);
        let resets = m.capture || program.pieces[m.piece as usize].promotion.is_some();
        let clock = if resets { 0 } else { self.clock() + 1 };
        self.positions.push(next);
        self.clocks.push(clock);
        self.played.push(m);
        self.settle(program);
    }

    /// Takes back the last move, if there is one.
    pub fn undo(&mut self, program: &Program) -> bool {
        if self.played.pop().is_none() {
            return false;
        }
        self.positions.pop();
        self.clocks.pop();
        self.settle(program);
        true
    }

    /// Goes back to the start position.
    pub fn reset(&mut self, program: &Program) {
        self.positions.truncate(1);
        self.clocks.truncate(1);
        self.played.clear();
        self.settle(program);
    }

    fn clock(&self) -> u32 {
        *self.clocks.last().expect("one clock per position")
    }

    /// Works out the moves and the outcome after the position changes. A win or a
    /// position with no moves comes first; a draw by history only ends a game that would
    /// otherwise go on.
    fn settle(&mut self, program: &Program) {
        let pos = *self.position();
        self.moves = program.legal_moves(&pos);
        self.outcome = program
            .outcome(&pos, &self.moves)
            .or_else(|| self.history_draw(program).map(Outcome::Draw));
        if self.outcome.is_some() {
            self.moves.clear();
        }
    }

    fn history_draw(&self, program: &Program) -> Option<DrawReason> {
        let clock = self.clock();
        if program.draws.contains(&DrawDef::FiftyMoves) && clock >= FIFTY_MOVES {
            return Some(DrawReason::FiftyMoves);
        }
        if program.draws.contains(&DrawDef::Repetition) {
            // A capture or promoting move can't be undone, so only positions since the
            // last one can repeat. Same player to move means every second position.
            let now = self.key(program, self.positions.len() - 1);
            let same = (1..=clock as usize / 2)
                .map(|back| self.positions.len() - 1 - 2 * back)
                .filter(|&i| self.key(program, i) == now)
                .count();
            if same >= 2 {
                return Some(DrawReason::Repetition);
            }
        }
        None
    }

    /// A position as repetition sees it: the en passant square only counts while a
    /// capture on it is actually possible.
    fn key(&self, program: &Program, index: usize) -> Position {
        let mut pos = self.positions[index];
        if pos.ep.is_some() {
            let can_take = program
                .legal_moves(&pos)
                .iter()
                .any(|m| matches!(m.kind, MoveKind::EnPassant { .. }));
            if !can_take {
                pos.ep = None;
            }
        }
        pos
    }
}
