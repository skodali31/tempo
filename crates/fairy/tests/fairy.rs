//! These tests need `fairy-stockfish` on the `PATH`, so they don't run by default:
//! `cargo test --release -p tempo-fairy -- --ignored`.

use tempo_fairy::{GAMES, compare};

#[test]
#[ignore = "needs fairy-stockfish: cargo test --release -p tempo-fairy -- --ignored"]
fn every_game_agrees_with_fairy_stockfish() {
    for &(file, variant) in GAMES {
        let report = compare(file, variant, 30, 3, 10).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(report.games, 30, "{variant}");
    }
}

#[test]
#[ignore = "needs fairy-stockfish: cargo test --release -p tempo-fairy -- --ignored"]
fn a_wrong_game_is_caught() {
    // Chess rules checked against Atomic must disagree as soon as a capture is possible.
    let err = compare("chess.tempo", "atomic", 30, 3, 10).unwrap_err();
    assert!(err.contains("atomic, game 0"), "{err}");
}
