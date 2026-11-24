//! The variant games must match the published perft counts for their own rules, and
//! handle the cases that set them apart from chess.

use std::fs;
use std::path::Path;

use tempo::{Program, Vm};

fn load(name: &str) -> Program {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name);
    tempo::load(&fs::read_to_string(path).unwrap()).unwrap()
}

/// Published counts: a position and the number of move sequences at depth 1, 2, ...
struct Case {
    fen: &'static str,
    nodes: &'static [u64],
}

const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

/// Antichess from the start: captures are forced, so the counts fall behind chess
/// from depth 3 on.
const ANTICHESS: &[Case] = &[Case {
    fen: "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w - - 0 1",
    nodes: &[20, 400, 8_067, 153_299, 2_732_672],
}];

/// Atomic: the start position, and two middlegames with many captures.
const ATOMIC: &[Case] = &[
    Case {
        fen: START,
        nodes: &[20, 400, 8_902, 197_326, 4_864_979],
    },
    Case {
        fen: "rn2kb1r/1pp1p2p/p2q1pp1/3P4/2P3b1/4PN2/PP3PPP/R2QKB1R b KQkq - 0 1",
        nodes: &[0, 0, 0, 1_434_825],
    },
    Case {
        fen: "rn1qkb1r/p5pp/2p5/3p4/N3P3/5P2/PPP4P/R1BQK3 w Qkq - 0 1",
        nodes: &[0, 0, 0, 714_499],
    },
];

/// Checks every published count (0 means not published) in the VM, and the smaller
/// ones in the interpreter too.
fn check(file: &str, cases: &[Case]) {
    let program = load(file);
    let vm = Vm::new(&program).unwrap();
    for case in cases {
        let pos = program.position_from_fen(case.fen).unwrap();
        let fast = vm.position(&pos);
        for (i, &expected) in case.nodes.iter().enumerate() {
            let depth = i as u32 + 1;
            if expected == 0 {
                continue;
            }
            let at = format!("{file}: {} at depth {depth}", case.fen);
            assert_eq!(vm.perft(&fast, depth), expected, "VM, {at}");
            if expected <= 200_000 {
                assert_eq!(program.perft(&pos, depth), expected, "interpreter, {at}");
            }
        }
    }
}

#[test]
fn antichess_matches_published_perft() {
    check("antichess.tempo", ANTICHESS);
}

#[test]
fn atomic_matches_published_perft() {
    check("atomic.tempo", ATOMIC);
}

#[test]
fn atomic_kings_side_by_side_are_never_in_check() {
    let program = load("atomic.tempo");
    let vm = Vm::new(&program).unwrap();
    // The rook can't take White's king: the blast would destroy Black's own king. So
    // White isn't in check, and may step anywhere next to Black's king, but not to f4.
    let pos = program
        .position_from_fen("8/8/8/8/3kK2r/8/8/8 w - - 0 1")
        .unwrap();
    let mut names: Vec<String> = program
        .legal_moves(&pos)
        .iter()
        .map(|m| program.move_name(m))
        .collect();
    names.sort();
    assert_eq!(names, ["e4d3", "e4d5", "e4e3", "e4e5", "e4f3", "e4f5"]);
    assert!(!program.in_check(&pos));
    let fast = vm.position(&pos);
    assert!(!vm.in_check(&fast));
    assert_eq!(vm.legal_moves(&fast).len(), 6);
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
