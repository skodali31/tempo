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
    assert!(state.contains(r#""reason":"checkmate","text":"Black wins by checkmate""#));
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

#[test]
fn outlines_list_every_line() {
    let outline = tempo_web::outline::outline(&example("chess.tempo")).unwrap();
    assert!(
        outline.starts_with(r#"[{"kind":"comment","text":"Standard chess, written in Tempo."}"#),
        "{outline}"
    );
    for part in [
        r#"{"kind":"step","dirs":["forward"],"distance":2,"mode":"quiet","fromRank":2}"#,
        r#"{"kind":"promote","rank":8,"to":["queen","rook","bishop","knight"]}"#,
        r#"{"kind":"slide","dirs":["all"],"limit":null,"mode":"","fromRank":null}"#,
        r#"{"kind":"leap","dx":1,"dy":2,"mode":"","fromRank":null}"#,
        r#"{"kind":"castle","name":"kingside","kingFrom":"e1","kingTo":"g1","rookFrom":"h1","rookTo":"f1"}"#,
        r#"{"kind":"rule","rule":"en-passant"},{"kind":"win","by":"checkmate"},{"kind":"draw","by":"stalemate"}"#,
    ] {
        assert!(outline.contains(part), "{part}\n{outline}");
    }
    let atomic = tempo_web::outline::outline(&example("atomic.tempo")).unwrap();
    assert!(atomic.contains(r#"{"kind":"explosions","radius":1,"spare":["pawn"]}"#));
    // Meaning-level mistakes still make an outline; syntax errors don't.
    assert!(tempo_web::outline::outline("piece a A { step all }\nwin by capturing ghost").is_ok());
    assert!(tempo_web::outline::outline("piece a A { step }").is_err());
}

#[test]
fn the_computer_answers_with_a_legal_move_until_the_game_ends() {
    let mut s = Session::new(&example("chess.tempo")).unwrap();
    for _ in 0..6 {
        let m = s
            .best_move(2, 20_000, 0, 0)
            .expect("the game is still going");
        assert!(s.play(&m), "{m} should be legal");
    }
    // Fool's mate leaves Black nothing to answer with.
    let mut s = Session::new(&example("chess.tempo")).unwrap();
    for m in ["f2f3", "e7e5", "g2g4", "d8h4"] {
        assert!(s.play(m));
    }
    assert_eq!(s.best_move(2, 20_000, 0, 0), None);
}

#[test]
fn reports_lost_pieces_and_values() {
    let mut s = Session::new(&example("chess.tempo")).unwrap();
    let state = s.state();
    assert!(state.contains(r#""lost":{"white":[],"black":[]}"#));
    assert!(state.contains(r#""name":"pawn","symbol":"P","royal":false,"value":100"#));
    assert!(state.contains(r#""material":true"#));
    // White takes a pawn, then Black takes the knight that took it.
    for m in [
        "e2e4", "d7d5", "e4d5", "g8f6", "b1c3", "f6d5", "c3d5", "d8d5",
    ] {
        assert!(s.play(m), "{m}");
    }
    // Pieces are listed by index: 0 is the pawn, 1 the knight.
    assert!(
        s.state()
            .contains(r#""lost":{"white":[1,0],"black":[1,0]}"#)
    );

    let anti = Session::new(&example("antichess.tempo")).unwrap();
    assert!(anti.state().contains(r#""material":false"#));
}

#[test]
fn says_when_moves_are_forced() {
    let mut s = Session::new(&example("chess.tempo")).unwrap();
    assert!(s.state().contains(r#""forced":[]"#));
    // Check: only moves that answer it are allowed.
    for m in ["e2e4", "f7f6", "d1h5"] {
        assert!(s.play(m), "{m}");
    }
    assert!(
        s.state().contains(r#""forced":["check","only"]"#),
        "g7g6 is the one reply"
    );

    // Forced captures: once a capture is possible, it's the only kind of move.
    let mut anti = Session::new(&example("antichess.tempo")).unwrap();
    assert!(anti.state().contains(r#""forced":[]"#));
    for m in ["e2e4", "d7d5"] {
        assert!(anti.play(m), "{m}");
    }
    assert!(
        anti.state().contains(r#""forced":["capture","only"]"#),
        "e4d5 is the one capture"
    );
}
