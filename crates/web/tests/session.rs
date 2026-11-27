//! The playground's game session, tested without a browser.

use std::fs;
use std::path::Path;

use tempo_web::{Session, check};

fn example(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name);
    fs::read_to_string(path).unwrap()
}

#[test]
fn plays_and_takes_back_moves() {
    let mut s = Session::new(&example("chess.tempo")).unwrap();
    assert!(s.state().contains(r#""turn":"white""#));
    assert!(!s.play("e2e5"));
    for m in ["f2f3", "e7e5", "g2g4", "d8h4"] {
        assert!(s.play(m), "{m}");
    }
    let state = s.state();
    assert!(state.contains(r#""moves":[]"#));
    assert!(state.contains(r#""check":true"#));
    assert!(state.contains(r#""text":"Black wins by checkmate""#));
    assert!(state.contains(r#""history":["f2f3","e7e5","g2g4","d8h4"]"#));
    assert!(s.undo());
    assert!(s.state().contains(r#""outcome":null"#));
    s.reset();
    assert!(!s.undo());
    assert_eq!(s.perft(3), 8_902);
}

#[test]
fn promotions_are_named_by_the_new_piece() {
    let source = example("chess.tempo").replace(
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR",
        "r3k2r/1P6/8/8/8/8/8/R3K2R",
    );
    let mut s = Session::new(&source).unwrap();
    assert!(s.state().contains(r#""name":"b7b8n""#));
    assert!(s.play("b7b8q"));
}

#[test]
fn errors_say_where_and_what() {
    let source = example("chess.tempo").replace("slide diagonal", "slide diagnol");
    let errors = Session::new(&source).err().unwrap();
    assert!(errors.starts_with(r#"[{"message":"#), "{errors}");
    assert!(
        errors.contains(r#""line":16,"col":24,"endLine":16,"endCol":31"#),
        "{errors}"
    );
    assert!(errors.contains("did you mean 'diagonal'?"), "{errors}");
    assert_eq!(check(&source), errors);
    assert_eq!(check(&example("atomic.tempo")), "[]");
}
