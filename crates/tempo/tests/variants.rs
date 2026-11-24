//! The variant games must match the published perft counts for their own rules.

use std::fs;
use std::path::Path;

use tempo::{Program, Vm};

fn load(name: &str) -> Program {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name);
    tempo::load(&fs::read_to_string(path).unwrap()).unwrap()
}

/// Antichess from the start: captures are forced, so the counts fall behind chess
/// from depth 3 on.
const ANTICHESS_START: &[u64] = &[20, 400, 8_067, 153_299, 2_732_672];

/// Checks the start position's counts in both the interpreter and the VM.
fn check_start(file: &str, counts: &[u64]) {
    let program = load(file);
    let vm = Vm::new(&program).unwrap();
    let (start, fast) = (program.start_position(), vm.start_position());
    for (i, &expected) in counts.iter().enumerate() {
        let depth = i as u32 + 1;
        assert_eq!(
            vm.perft(&fast, depth),
            expected,
            "{file}: VM at depth {depth}"
        );
        if expected <= 200_000 {
            let got = program.perft(&start, depth);
            assert_eq!(got, expected, "{file}: interpreter at depth {depth}");
        }
    }
}

#[test]
fn antichess_matches_published_perft() {
    check_start("antichess.tempo", ANTICHESS_START);
}

#[test]
fn king_of_the_hill_ends_when_a_king_reaches_the_center() {
    let program = load("king_of_the_hill.tempo");
    let vm = Vm::new(&program).unwrap();
    // White's king has just walked to e4.
    let fen = "rnbqkbnr/pppppppp/8/8/4K3/8/PPPPPPPP/RNBQ1BNR b kq - 0 1";
    let pos = program.position_from_fen(fen).unwrap();
    assert!(program.game_over(&pos));
    assert!(program.legal_moves(&pos).is_empty());
    assert!(vm.legal_moves(&vm.position(&pos)).is_empty());
    // One step short, the game goes on.
    let fen = "rnbqkbnr/pppppppp/8/8/8/4K3/PPPPPPPP/RNBQ1BNR b kq - 0 1";
    let pos = program.position_from_fen(fen).unwrap();
    assert!(!program.game_over(&pos));
    assert_eq!(program.legal_moves(&pos).len(), 20);
}
