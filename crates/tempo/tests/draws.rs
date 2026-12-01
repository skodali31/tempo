//! Draws that depend on the game so far: repetition and the fifty-move rule.

use std::fs;
use std::path::Path;

use tempo::Program;
use tempo::game::Game;
use tempo::interp::{DrawReason, Outcome};

/// Chess with only the given draw lines: the example's own are taken out first.
fn chess(extra: &str) -> Program {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/chess.tempo");
    let text = fs::read_to_string(path).unwrap();
    let rules: String = text
        .lines()
        .filter(|line| !line.starts_with("draw by"))
        .map(|line| format!("{line}\n"))
        .collect();
    let source = rules + extra;
    tempo::load(&source).unwrap()
}

fn play(program: &Program, game: &mut Game, moves: &str) {
    for name in moves.split_whitespace() {
        assert!(game.outcome().is_none(), "the game ended before {name}");
        let m = *game
            .moves()
            .iter()
            .find(|m| program.move_name(m) == name)
            .unwrap_or_else(|| panic!("{name} isn't legal"));
        game.play(program, m);
    }
}

const KNIGHTS_OUT_AND_BACK: &str = "g1f3 g8f6 f3g1 f6g8";

#[test]
fn the_same_position_three_times_is_a_draw() {
    let program = chess("draw by repetition\n");
    let mut game = Game::new(&program, program.start_position());
    play(&program, &mut game, KNIGHTS_OUT_AND_BACK);
    assert_eq!(game.outcome(), None, "twice is not enough");
    play(&program, &mut game, KNIGHTS_OUT_AND_BACK);
    assert_eq!(game.outcome(), Some(Outcome::Draw(DrawReason::Repetition)));
    assert!(game.moves().is_empty());

    // Taking a move back un-draws the game.
    assert!(game.undo(&program));
    assert_eq!(game.outcome(), None);
    assert!(!game.moves().is_empty());
}

#[test]
fn repetition_only_counts_when_the_rules_say_so() {
    let program = chess("");
    let mut game = Game::new(&program, program.start_position());
    play(&program, &mut game, KNIGHTS_OUT_AND_BACK);
    play(&program, &mut game, KNIGHTS_OUT_AND_BACK);
    play(&program, &mut game, KNIGHTS_OUT_AND_BACK);
    assert_eq!(game.outcome(), None);
}

#[test]
fn an_en_passant_square_nobody_can_use_does_not_change_the_position() {
    // After e4, Black can't capture en passant, so the position after e4 is the same as
    // the one the knights come back to.
    let program = chess("draw by repetition\n");
    let mut game = Game::new(&program, program.start_position());
    play(&program, &mut game, "e2e4");
    play(&program, &mut game, "g8f6 g1f3 f6g8 f3g1");
    assert_eq!(game.outcome(), None);
    play(&program, &mut game, "g8f6 g1f3 f6g8 f3g1");
    assert_eq!(game.outcome(), Some(Outcome::Draw(DrawReason::Repetition)));
}

/// The rook goes round a square while the black king steps back and forth. Positions
/// repeat, but these games only have the fifty-move rule.
const SHUFFLE: &str = "a1a2 h8g8 a2b2 g8h8 b2b1 h8g8 b1a1 g8h8";

#[test]
fn fifty_moves_each_without_a_capture_is_a_draw() {
    let program = chess("draw by fifty-moves\n");
    let start = program
        .position_from_fen("7k/8/8/8/8/8/8/R3K3 w - - 0 1")
        .unwrap();
    let mut game = Game::new(&program, start);
    for _ in 0..12 {
        play(&program, &mut game, SHUFFLE);
    }
    // 96 moves so far; the 100th ends the game.
    play(&program, &mut game, "a1a2 h8g8 a2b2");
    assert_eq!(game.outcome(), None);
    play(&program, &mut game, "g8h8");
    assert_eq!(game.outcome(), Some(Outcome::Draw(DrawReason::FiftyMoves)));
}

#[test]
fn a_pawn_move_starts_the_fifty_moves_again() {
    let program = chess("draw by fifty-moves\n");
    let start = program
        .position_from_fen("7k/8/8/8/8/8/P7/R3K3 w - - 0 1")
        .unwrap();
    let mut game = Game::new(&program, start);
    let shuffle = "a1b1 h8g8 b1c1 g8h8 c1b1 h8g8 b1a1 g8h8";
    for _ in 0..12 {
        play(&program, &mut game, shuffle);
    }
    play(&program, &mut game, "a2a3 h8g8");
    // The king now starts on g8.
    let shuffle = "a1b1 g8h8 b1c1 h8g8 c1b1 g8h8 b1a1 h8g8";
    for _ in 0..12 {
        play(&program, &mut game, shuffle);
    }
    play(&program, &mut game, "a1b1 g8h8");
    assert_eq!(game.outcome(), None, "99 moves since the pawn moved");
    play(&program, &mut game, "b1c1");
    assert_eq!(game.outcome(), Some(Outcome::Draw(DrawReason::FiftyMoves)));
}
