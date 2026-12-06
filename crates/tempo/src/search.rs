//! A small computer opponent that works for any variant.
//!
//! It looks a few moves ahead with alpha-beta search on the interpreter's move
//! generator and scores the positions it reaches by material. Nothing in it knows chess:
//!
//! - **Piece values** come from the rules. A piece is worth more the more squares it
//!   can reach on an empty board, so a queen beats a rook beats a knight without anyone
//!   writing those numbers down.
//! - **Winning and losing** come from [`Program::outcome`], so checkmate, capturing the
//!   king, or reaching the hill all count, whatever the rules file says.
//! - **Antichess-style games** (`win by no-moves`) flip the score, since there the
//!   player with less material is ahead.
//!
//! The search deepens one move at a time and stops early once it has looked at
//! `max_nodes` positions, so a slow variant still answers in reasonable time. Given the
//! game so far, it treats going back to an earlier position as a draw, so it won't
//! throw away a won game by repeating moves.

use crate::ast::DrawDef;
use crate::check::{MoveMode, Side, WinRule};
use crate::interp::{Move, Outcome, Position};
use crate::ir::{Program, Reach};

/// A win is worth this much, less one per move it takes to get there, so the engine
/// takes the fastest win and puts off a loss as long as it can.
const WIN: i32 = 1_000_000;
/// Following captures past the search depth stops after this many, so a long chain
/// can't run away.
const CAPTURE_DEPTH: u32 = 8;

/// What the search found.
#[derive(Clone, Copy, Debug)]
pub struct Found {
    pub best: Move,
    /// From the mover's side, in hundredths of a pawn-like piece. Above [`WIN`] minus a
    /// few hundred means a forced win.
    pub score: i32,
    /// How many moves ahead the last finished search looked.
    pub depth: u32,
    pub nodes: u64,
}

pub struct Search<'a> {
    program: &'a Program,
    /// Each piece's value, by index into `program.pieces`.
    values: Vec<i32>,
    /// Material counts against you in games won by running out of pieces and moves.
    sign: i32,
    nodes: u64,
    max_nodes: u64,
    /// Whether coming back to a position counts as a draw (`draw by repetition`).
    repetition: bool,
    /// Positions from the game so far, then the ones on the line being searched.
    seen: Vec<Position>,
    /// Each move at the top gets up to this much added or taken away at random, so an
    /// easy opponent doesn't play the same game every time.
    noise: i32,
    rng: u64,
}

impl<'a> Search<'a> {
    pub fn new(program: &'a Program) -> Search<'a> {
        let sign = if program.wins.contains(&WinRule::NoMoves) {
            -1
        } else {
            1
        };
        Search {
            program,
            values: piece_values(program),
            sign,
            nodes: 0,
            max_nodes: u64::MAX,
            repetition: program.draws.contains(&DrawDef::Repetition),
            seen: Vec::new(),
            noise: 0,
            rng: 0,
        }
    }

    /// The positions played so far in the game. Where the rules draw by repetition, the
    /// search scores going back to one of them as a draw: good when behind, bad when
    /// ahead. Only positions since the last capture or promoting move can come back.
    pub fn history(mut self, positions: &[Position]) -> Search<'a> {
        self.seen = positions.to_vec();
        self
    }

    /// Makes the choice at the top a little random: each move's score moves by up to
    /// `amount` either way. `seed` picks the random numbers.
    pub fn noise(mut self, amount: i32, seed: u64) -> Search<'a> {
        self.noise = amount.max(0);
        // Any seed, zero included, gives a working xorshift state.
        self.rng = seed ^ 0x9E37_79B9_7F4A_7C15;
        self
    }

    fn random(&mut self, amount: i32) -> i32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng % (2 * amount as u64 + 1)) as i32 - amount
    }

    /// Stops deepening once this many positions have been looked at.
    pub fn max_nodes(mut self, n: u64) -> Search<'a> {
        self.max_nodes = n;
        self
    }

    /// The value the engine gives each piece, by index into the program's pieces.
    pub fn values(&self) -> &[i32] {
        &self.values
    }

    /// The best move found looking up to `depth` moves ahead, or `None` if there are no
    /// legal moves.
    pub fn best_move(&mut self, pos: &Position, depth: u32) -> Option<Found> {
        let mut moves = self.program.legal_moves(pos);
        if moves.is_empty() {
            return None;
        }
        self.nodes = 0;
        self.seen.push(*pos);
        self.order(pos, &mut moves);
        let mut found = Found {
            best: moves[0],
            score: 0,
            depth: 0,
            nodes: 0,
        };
        for d in 1..=depth.max(1) {
            let mut alpha = -WIN - 1;
            let mut best = None;
            for (i, m) in moves.iter().enumerate() {
                let next = self.program.make(pos, m);
                // With noise, every move needs its real score rather than "no better
                // than the best so far", so the search can't cut any short.
                let bound = if self.noise > 0 { -WIN - 1 } else { alpha };
                let mut score = -self.negamax(&next, d - 1, -WIN - 1, -bound, 1);
                if self.out_of_nodes() && d > 1 {
                    break;
                }
                if self.noise > 0 && score.abs() < WIN - 1000 {
                    score += self.random(self.noise);
                }
                if score > alpha {
                    alpha = score;
                    best = Some(i);
                }
            }
            let Some(i) = best else { break };
            if self.out_of_nodes() && d > 1 {
                break;
            }
            found = Found {
                best: moves[i],
                score: alpha,
                depth: d,
                nodes: self.nodes,
            };
            // Look at the best move first next time round: alpha-beta prunes most when
            // the best move comes first.
            moves[..=i].rotate_right(1);
            if alpha.abs() > WIN - 1000 || self.out_of_nodes() {
                break;
            }
        }
        self.seen.pop();
        found.nodes = self.nodes;
        Some(found)
    }

    fn out_of_nodes(&self) -> bool {
        self.nodes >= self.max_nodes
    }

    /// The score of `pos` for the side to move, looking `depth` moves ahead.
    fn negamax(&mut self, pos: &Position, depth: u32, mut alpha: i32, beta: i32, ply: i32) -> i32 {
        self.nodes += 1;
        if self.repetition && self.seen.contains(pos) {
            return 0;
        }
        let mut moves = self.program.legal_moves(pos);
        if let Some(outcome) = self.program.outcome(pos, &moves) {
            return self.final_score(pos, outcome, ply);
        }
        if depth == 0 {
            return self.captures(pos, alpha, beta, ply, CAPTURE_DEPTH);
        }
        if self.out_of_nodes() {
            return self.evaluate(pos);
        }
        self.order(pos, &mut moves);
        self.seen.push(*pos);
        let mut best = -WIN - 1;
        for m in &moves {
            let next = self.program.make(pos, m);
            let score = -self.negamax(&next, depth - 1, -beta, -alpha, ply + 1);
            best = best.max(score);
            alpha = alpha.max(score);
            if alpha >= beta {
                break;
            }
        }
        self.seen.pop();
        best
    }

    /// Past the search depth, keeps playing captures until the position is quiet, so a
    /// piece left hanging on the last move isn't counted as safe.
    fn captures(&mut self, pos: &Position, mut alpha: i32, beta: i32, ply: i32, left: u32) -> i32 {
        self.nodes += 1;
        let mut moves = self.program.legal_moves(pos);
        if let Some(outcome) = self.program.outcome(pos, &moves) {
            return self.final_score(pos, outcome, ply);
        }
        let standing = self.evaluate(pos);
        // With forced captures, a player can't decline to capture, so stopping here
        // isn't a choice they have.
        let may_stop = !self.program.forced_captures || !moves.iter().any(|m| m.capture);
        if may_stop {
            if standing >= beta {
                return standing;
            }
            alpha = alpha.max(standing);
        }
        if left == 0 || self.out_of_nodes() {
            return standing;
        }
        moves.retain(|m| m.capture || m.promotion.is_some());
        if moves.is_empty() {
            return standing;
        }
        self.order(pos, &mut moves);
        let mut best = if may_stop { standing } else { -WIN - 1 };
        for m in &moves {
            let next = self.program.make(pos, m);
            let score = -self.captures(&next, -beta, -alpha, ply + 1, left - 1);
            best = best.max(score);
            alpha = alpha.max(score);
            if alpha >= beta {
                break;
            }
        }
        best
    }

    fn final_score(&self, pos: &Position, outcome: Outcome, ply: i32) -> i32 {
        match outcome {
            Outcome::Draw(_) => 0,
            Outcome::Win(side, _) if side == pos.side_to_move() => WIN - ply,
            Outcome::Win(..) => -(WIN - ply),
        }
    }

    /// Material for the side to move minus the other side's, plus a little for pieces
    /// near the middle and promoting pieces closer to promotion.
    pub fn evaluate(&self, pos: &Position) -> i32 {
        let p = self.program;
        let (w, h) = (p.width as i32, p.height as i32);
        let us = pos.side_to_move();
        let mut score = 0;
        for sq in 0..(w * h) {
            let Some((side, piece)) = pos.at(sq as u8) else {
                continue;
            };
            let (file, rank) = (sq % w, sq / w);
            let mut value = self.values[piece as usize] * self.sign;
            // Up to 12 for the middle of the board: a square is as central as its
            // smaller distance from an edge, across or up and down.
            let middle = file.min(w - 1 - file).min(rank.min(h - 1 - rank)).min(4);
            value += 3 * middle;
            if let Some((promote_rank, _)) = &p.pieces[piece as usize].promotion {
                let own = if side == Side::White {
                    rank
                } else {
                    h - 1 - rank
                };
                let to_go = (*promote_rank as i32 - own).abs();
                value += 4 * (h - to_go).max(0);
            }
            score += if side == us { value } else { -value };
        }
        score
    }

    /// Puts likely good moves first: promotions, then captures of the most valuable
    /// piece by the least valuable one.
    fn order(&self, pos: &Position, moves: &mut [Move]) {
        let value = |piece: u8| self.values[piece as usize];
        moves.sort_by_cached_key(|m| {
            let mut key = 0;
            if let Some(p) = m.promotion {
                key += 10 * value(p);
            }
            if m.capture {
                let victim = pos.at(m.to).map_or(value(m.piece), |(_, p)| value(p));
                key += 10 * victim - value(m.piece) + 1;
            }
            -key
        });
    }
}

/// Each piece's value: how many squares it reaches on average from every square of an
/// empty board, raised to the power 0.75 so long-range pieces aren't overvalued. For
/// chess this gives roughly pawn 100, knight 290, bishop 420, rook 600, queen 870.
/// Royal pieces are worth nothing here: losing them is scored by the win rules instead.
fn piece_values(program: &Program) -> Vec<i32> {
    let (w, h) = (program.width as i32, program.height as i32);
    let mobility = |atoms: &[crate::ir::Atom]| -> f64 {
        let mut total = 0.0;
        for rank in 0..h {
            for file in 0..w {
                for a in atoms {
                    // Moves only allowed from one rank, like a pawn's first double
                    // step, add little over a game.
                    if a.from_rank.is_some() {
                        continue;
                    }
                    let weight = match a.mode {
                        MoveMode::Both => 1.0,
                        MoveMode::Quiet | MoveMode::Capture => 0.5,
                    };
                    let (dx, dy) = (a.dx as i32, a.dy as i32);
                    let on = |k: i32| {
                        let (f, r) = (file + k * dx, rank + k * dy);
                        (0..w).contains(&f) && (0..h).contains(&r)
                    };
                    let reach = match a.reach {
                        Reach::Leap => on(1) as u32,
                        Reach::Run { distance } => on(distance as i32) as u32,
                        Reach::Ride { max } => {
                            (1..=max as i32).take_while(|&k| on(k)).count() as u32
                        }
                    };
                    total += weight * reach as f64;
                }
            }
        }
        total / (w * h) as f64
    };
    let raw: Vec<f64> = program
        .pieces
        .iter()
        .map(|p| {
            if p.royal {
                0.0
            } else {
                mobility(&p.atoms).powf(0.75)
            }
        })
        .collect();
    // Scale so the weakest piece that isn't royal is worth 100.
    let weakest = raw
        .iter()
        .copied()
        .filter(|&v| v > 0.0)
        .fold(f64::INFINITY, f64::min);
    raw.iter()
        .map(|&v| {
            if v > 0.0 {
                (100.0 * v / weakest).round() as i32
            } else {
                0
            }
        })
        .collect()
}
