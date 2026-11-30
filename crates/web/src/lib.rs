//! Tempo in the browser: a rules file in, a playable game out.
//!
//! [`Session`] holds a game being played and describes it as JSON for the page. It is
//! plain Rust so it can be tested without a browser; [`Game`] is the thin wrapper that
//! `wasm-bindgen` exports to JavaScript. The game runs on the interpreter, the simplest
//! of Tempo's three modes, since a person clicking moves never needs more speed.

use tempo::check::Side;
use tempo::interp::{Move, Outcome, Position, WinReason};
use tempo::{Diagnostic, Program};
use wasm_bindgen::prelude::*;

mod json;
pub mod outline;
use json::Json;

/// A game loaded from a rules file, with the moves played so far.
pub struct Session {
    program: Program,
    /// The start position, then the position after each move in `played`.
    positions: Vec<Position>,
    played: Vec<Move>,
    /// Legal moves in the current position.
    moves: Vec<Move>,
}

impl Session {
    /// Compiles a rules file. On failure, returns the problems as a JSON list.
    pub fn new(source: &str) -> Result<Session, String> {
        let program = tempo::load(source).map_err(|errors| errors_json(source, &errors))?;
        let start = program.start_position();
        let moves = program.legal_moves(&start);
        Ok(Session {
            program,
            positions: vec![start],
            played: Vec::new(),
            moves,
        })
    }

    fn position(&self) -> &Position {
        self.positions
            .last()
            .expect("there is always a start position")
    }

    /// Plays a legal move by its name, like `e2e4` or `e7e8q`.
    pub fn play(&mut self, name: &str) -> bool {
        let Some(m) = self
            .moves
            .iter()
            .find(|m| self.program.move_name(m) == name)
            .copied()
        else {
            return false;
        };
        let next = self.program.make(self.position(), &m);
        self.moves = self.program.legal_moves(&next);
        self.positions.push(next);
        self.played.push(m);
        true
    }

    /// Takes back the last move.
    pub fn undo(&mut self) -> bool {
        if self.played.pop().is_none() {
            return false;
        }
        self.positions.pop();
        self.moves = self.program.legal_moves(self.position());
        true
    }

    /// Goes back to the start position.
    pub fn reset(&mut self) {
        self.positions.truncate(1);
        self.played.clear();
        self.moves = self.program.legal_moves(self.position());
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
        let pieces = Json::list(p.pieces.iter().map(|piece| {
            Json::object([
                ("name", piece.name.as_str().into()),
                ("symbol", piece.symbol.to_string().into()),
                ("royal", piece.royal.into()),
            ])
        }));
        let moves = Json::list(self.moves.iter().map(|m| move_json(p, m)));
        let history = Json::list(self.played.iter().map(|m| p.move_name(m).into()));
        let outcome = match p.outcome(pos, &self.moves) {
            None => Json::Null,
            Some(o) => {
                let winner = match o {
                    Outcome::Win(s, _) => side(s).into(),
                    Outcome::Draw => Json::Null,
                };
                Json::object([("winner", winner), ("text", outcome_text(p, o).into())])
            }
        };
        let check = p.pieces.iter().any(|piece| piece.royal) && p.in_check(pos);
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
                self.played.last().map_or(Json::Null, |m| move_json(p, m)),
            ),
            ("check", check.into()),
            ("outcome", outcome),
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

fn outcome_text(p: &Program, outcome: Outcome) -> String {
    let side = |s: Side| match s {
        Side::White => "White",
        Side::Black => "Black",
    };
    match outcome {
        Outcome::Draw => "Draw: no legal moves".to_string(),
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
