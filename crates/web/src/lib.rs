//! Tempo in the browser: a rules file in, a playable game out.
//!
//! [`Session`] holds a game being played and describes it as JSON for the page. It is
//! plain Rust so it can be tested without a browser; [`Game`] is the thin wrapper that
//! `wasm-bindgen` exports to JavaScript. The game runs on the interpreter, the simplest
//! of Tempo's three modes, since a person clicking moves never needs more speed, and
//! keeps its history in a [`game::Game`] so draws by repetition and fifty moves count.

use tempo::check::{Side, WinRule};
use tempo::game;
use tempo::interp::{DrawReason, Move, Outcome, Position, WinReason};
use tempo::search::Search;
use tempo::{Diagnostic, Program};
use wasm_bindgen::prelude::*;

mod json;
pub mod outline;
use json::Json;

/// A game loaded from a rules file, with the moves played so far.
pub struct Session {
    program: Program,
    game: game::Game,
    /// What the computer thinks each piece is worth, a pawn being about 100.
    values: Vec<i32>,
}

impl Session {
    /// Compiles a rules file. On failure, returns the problems as a JSON list.
    pub fn new(source: &str) -> Result<Session, String> {
        let program = tempo::load(source).map_err(|errors| errors_json(source, &errors))?;
        let game = game::Game::new(&program, program.start_position());
        let values = Search::new(&program).values().to_vec();
        Ok(Session {
            program,
            game,
            values,
        })
    }

    fn position(&self) -> &Position {
        self.game.position()
    }

    /// Plays a legal move by its name, like `e2e4` or `e7e8q`.
    pub fn play(&mut self, name: &str) -> bool {
        let Some(m) = self
            .game
            .moves()
            .iter()
            .find(|m| self.program.move_name(m) == name)
            .copied()
        else {
            return false;
        };
        self.game.play(&self.program, m);
        true
    }

    /// Takes back the last move.
    pub fn undo(&mut self) -> bool {
        self.game.undo(&self.program)
    }

    /// Goes back to the start position.
    pub fn reset(&mut self) {
        self.game.reset(&self.program)
    }

    /// The computer's choice of move, looking up to `depth` moves ahead and at most
    /// `max_nodes` positions, or `None` once the game is over. `noise` makes it play
    /// less exactly (see [`Search::noise`]), with `seed` picking the random numbers.
    pub fn best_move(&self, depth: u32, max_nodes: u64, noise: i32, seed: u64) -> Option<String> {
        if self.game.moves().is_empty() {
            return None;
        }
        let found = Search::new(&self.program)
            .max_nodes(max_nodes)
            .history(self.game.recent_positions())
            .noise(noise, seed)
            .best_move(self.position(), depth)?;
        Some(self.program.move_name(&found.best))
    }

    /// Counts move sequences of `depth` moves from the current position.
    pub fn perft(&self, depth: u32) -> u64 {
        self.program.perft(self.position(), depth)
    }

    /// Everything the page draws, as JSON. See `web/src/tempo.ts` for the shape.
    pub fn state(&self) -> String {
        let p = &self.program;
        let pos = self.position();
        let side = |s: Side| match s {
            Side::White => "white",
            Side::Black => "black",
        };
        let squares = p.width as usize * p.height as usize;
        let board = Json::list((0..squares).map(|sq| match pos.at(sq as u8) {
            Some((s, piece)) => Json::object([("side", side(s).into()), ("piece", piece.into())]),
            None => Json::Null,
        }));
        let pieces = Json::list(p.pieces.iter().zip(&self.values).map(|(piece, &value)| {
            Json::object([
                ("name", piece.name.as_str().into()),
                ("symbol", piece.symbol.to_string().into()),
                ("royal", piece.royal.into()),
                ("value", (value.max(0) as usize).into()),
            ])
        }));
        // The pieces each side has lost since the start, most valuable first. A promotion
        // counts as losing the pawn; the piece it became doesn't make up for it here.
        let count = |at: &Position, s: Side| {
            let mut n = vec![0usize; p.pieces.len()];
            for sq in 0..squares {
                if let Some((owner, piece)) = at.at(sq as u8) {
                    if owner == s {
                        n[piece as usize] += 1;
                    }
                }
            }
            n
        };
        let lost = |s: Side| {
            let (before, now) = (count(self.game.start(), s), count(pos, s));
            let mut gone: Vec<usize> = (0..p.pieces.len())
                .flat_map(|i| std::iter::repeat_n(i, before[i].saturating_sub(now[i])))
                .collect();
            gone.sort_by_key(|&i| std::cmp::Reverse(self.values[i]));
            Json::list(gone.into_iter().map(Json::from))
        };
        let lost = Json::object([("white", lost(Side::White)), ("black", lost(Side::Black))]);
        // In games won by running out of moves, being ahead in pieces is no advantage.
        let material = !p.wins.contains(&WinRule::NoMoves);
        let moves = Json::list(self.game.moves().iter().map(|m| move_json(p, m)));
        let history = Json::list(self.game.played().iter().map(|m| p.move_name(m).into()));
        let outcome = match self.game.outcome() {
            None => Json::Null,
            Some(o) => {
                let winner = match o {
                    Outcome::Win(s, _) => side(s).into(),
                    Outcome::Draw(_) => Json::Null,
                };
                Json::object([
                    ("winner", winner),
                    ("reason", outcome_reason(o).into()),
                    ("text", outcome_text(p, o).into()),
                ])
            }
        };
        let check = p.pieces.iter().any(|piece| piece.royal) && p.in_check(pos);
        // Why the player to move has fewer choices than usual, so the page can say so.
        let moves_now = self.game.moves();
        let mut forced = Vec::new();
        if !moves_now.is_empty() {
            if p.forced_captures && moves_now.iter().all(|m| m.capture) {
                forced.push("capture");
            }
            if check {
                forced.push("check");
            }
            if moves_now.len() == 1 {
                forced.push("only");
            }
        }
        let forced = Json::list(forced.into_iter().map(Json::from));
        Json::object([
            ("name", p.name.as_str().into()),
            ("width", p.width.into()),
            ("height", p.height.into()),
            ("turn", side(pos.side_to_move()).into()),
            ("board", board),
            ("pieces", pieces),
            ("moves", moves),
            ("history", history),
            (
                "last",
                self.game
                    .played()
                    .last()
                    .map_or(Json::Null, |m| move_json(p, m)),
            ),
            ("check", check.into()),
            ("outcome", outcome),
            ("lost", lost),
            ("material", material.into()),
            ("forced", forced),
        ])
        .to_string()
    }
}

fn move_json(p: &Program, m: &Move) -> Json {
    Json::object([
        ("name", p.move_name(m).into()),
        ("from", m.from.into()),
        ("to", m.to.into()),
        ("promotion", m.promotion.map_or(Json::Null, Json::from)),
        ("capture", m.capture.into()),
    ])
}

/// How the game ended, as a short code the page can pick a headline for.
fn outcome_reason(outcome: Outcome) -> &'static str {
    match outcome {
        Outcome::Draw(DrawReason::NoMoves) => "stalemate",
        Outcome::Draw(DrawReason::Repetition) => "repetition",
        Outcome::Draw(DrawReason::FiftyMoves) => "fifty-moves",
        Outcome::Win(_, WinReason::Checkmate) => "checkmate",
        Outcome::Win(_, WinReason::NoMoves) => "no-moves",
        Outcome::Win(_, WinReason::Captured(_)) => "captured",
        Outcome::Win(_, WinReason::Reached(_)) => "reached",
    }
}

fn outcome_text(p: &Program, outcome: Outcome) -> String {
    let side = |s: Side| match s {
        Side::White => "White",
        Side::Black => "Black",
    };
    match outcome {
        Outcome::Draw(DrawReason::NoMoves) => "Draw: no legal moves".to_string(),
        Outcome::Draw(DrawReason::Repetition) => "Draw: the same position three times".to_string(),
        Outcome::Draw(DrawReason::FiftyMoves) => {
            "Draw: fifty moves each with no capture or promoting piece moved".to_string()
        }
        Outcome::Win(s, reason) => {
            let how = match reason {
                WinReason::Checkmate => "checkmate".to_string(),
                WinReason::NoMoves => "running out of moves".to_string(),
                WinReason::Captured(piece) => format!("taking every {}", p.pieces[piece].name),
                WinReason::Reached(piece) => {
                    format!("getting the {} to its goal", p.pieces[piece].name)
                }
            };
            format!("{} wins by {how}", side(s))
        }
    }
}

/// The problems in a rules file as JSON: message, where it starts and ends (1-based line
/// and column), the short label and help text, and the full message as the command line
/// prints it.
pub fn errors_json(source: &str, errors: &[Diagnostic]) -> String {
    let place = |offset: usize| {
        let before = &source[..offset.min(source.len())];
        let line = before.matches('\n').count() + 1;
        let col = before.chars().rev().take_while(|&c| c != '\n').count() + 1;
        (line, col)
    };
    Json::list(errors.iter().map(|d| {
        let (end_line, end_col) = place(d.span.end.max(d.span.start + 1));
        let text = |t: &Option<String>| t.as_deref().map_or(Json::Null, Json::from);
        Json::object([
            ("message", d.message.as_str().into()),
            ("line", (d.span.line as usize).into()),
            ("col", (d.span.col as usize).into()),
            ("endLine", end_line.into()),
            ("endCol", end_col.into()),
            ("label", text(&d.label)),
            ("help", text(&d.help)),
            ("rendered", d.render(source, "rules.tempo").into()),
        ])
    }))
    .to_string()
}

/// A game for JavaScript. `new Game(source)` throws the errors JSON if the rules don't
/// compile.
#[wasm_bindgen]
pub struct Game(Session);

#[wasm_bindgen]
impl Game {
    #[wasm_bindgen(constructor)]
    pub fn new(source: &str) -> Result<Game, JsValue> {
        Session::new(source)
            .map(Game)
            .map_err(|e| JsValue::from_str(&e))
    }

    pub fn state(&self) -> String {
        self.0.state()
    }

    pub fn play(&mut self, name: &str) -> bool {
        self.0.play(name)
    }

    pub fn undo(&mut self) -> bool {
        self.0.undo()
    }

    pub fn reset(&mut self) {
        self.0.reset()
    }

    /// The computer's move by name, or `undefined` once the game is over. The node
    /// budget and seed arrive as floats since JavaScript numbers are floats.
    #[wasm_bindgen(js_name = bestMove)]
    pub fn best_move(&self, depth: u32, max_nodes: f64, noise: i32, seed: f64) -> Option<String> {
        self.0
            .best_move(depth, max_nodes as u64, noise, seed as u64)
    }

    /// Returned as a float: JavaScript numbers hold counts this size exactly.
    pub fn perft(&self, depth: u32) -> f64 {
        self.0.perft(depth) as f64
    }
}

/// Checks a rules file without building a game: the errors JSON, `[]` if there are none.
#[wasm_bindgen]
pub fn check(source: &str) -> String {
    match tempo::compile(source) {
        Ok(_) => "[]".to_string(),
        Err(errors) => errors_json(source, &errors),
    }
}

/// The outline of a rules file for the visual builder (see [`outline`]). Throws the errors
/// JSON if the file can't be read.
#[wasm_bindgen(js_name = outline)]
pub fn outline_js(source: &str) -> Result<String, JsValue> {
    outline::outline(source).map_err(|e| JsValue::from_str(&errors_json(source, &[e])))
}
