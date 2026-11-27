//! Small games that once made the modes disagree or list a move twice. Each was found by
//! the fuzzer (`crates/fuzz`) and cut down by hand.

use tempo::{Program, Vm};

fn load(source: &str) -> Program {
    tempo::load(source).unwrap_or_else(|e| panic!("{e:?}"))
}

/// Legal move names from the start in both modes, which must agree and list each move
/// once.
fn start_moves(program: &Program) -> Vec<String> {
    let start = program.start_position();
    let mut names: Vec<String> = program
        .legal_moves(&start)
        .iter()
        .map(|m| program.move_name(m))
        .collect();
    names.sort();
    let vm = Vm::new(program).unwrap();
    let mut fast: Vec<String> = vm
        .legal_moves(&vm.start_position())
        .iter()
        .map(|m| vm.move_name(m))
        .collect();
    fast.sort();
    assert_eq!(fast, names);
    let mut unique = names.clone();
    unique.dedup();
    assert_eq!(unique, names, "a move is listed twice");
    names
}

#[test]
fn two_moves_to_the_same_square_are_one_move() {
    // The rook's slide and its three-square step backward both reach a1 from a4.
    let program = load(
        r#"game "Overlap"
        board 4 by 4
        piece king K { step all royal }
        piece rook R { slide orthogonal step backward 3 }
        setup "R2k/4/4/3K"
        win by checkmate"#,
    );
    let names = start_moves(&program);
    assert_eq!(names.iter().filter(|n| *n == "a4a1").count(), 1);
}

#[test]
fn a_promotion_choice_named_twice_is_one_move() {
    let program = load(
        r#"game "Twice"
        board 3 by 3
        piece king K { step all royal }
        piece pawn P { step forward promote on rank 3 to king king }
        setup "k2/2P/K2"
        win by capturing king"#,
    );
    let names = start_moves(&program);
    assert_eq!(names.iter().filter(|n| n.starts_with("c2c3")).count(), 1);
}

#[test]
fn promoting_to_a_royal_piece_must_leave_it_safe() {
    // The pawn may promote to a second king, but not onto a square the rook attacks.
    let program = load(
        r#"game "Royal promotion"
        board 4 by 4
        piece king K { step all royal }
        piece pawn P { step forward promote on rank 4 to king rook }
        piece rook R { slide orthogonal }
        setup "1r2/P3/4/3K"
        win by capturing king"#,
    );
    let names = start_moves(&program);
    assert!(names.contains(&"a3a4r".to_string()));
    assert!(!names.contains(&"a3a4k".to_string()));
}
