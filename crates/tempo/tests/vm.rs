//! The VM must produce exactly the interpreter's moves: the published perft counts for
//! chess, and the same legal moves as the interpreter in every position of random games,
//! for chess and the variants.

use std::fs;
use std::path::Path;

use tempo::{Program, Vm};
use tempo_baseline::reference::POSITIONS;

fn load(name: &str) -> Program {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name);
    tempo::load(&fs::read_to_string(path).unwrap()).unwrap()
}

fn check_reference(max_nodes: u64) {
    let vm = Vm::new(&load("chess.tempo")).unwrap();
    for case in POSITIONS {
        let pos = vm.position_from_fen(case.fen).unwrap();
        for (i, &expected) in case.nodes.iter().enumerate() {
            if expected > max_nodes {
                break;
            }
            let depth = i as u32 + 1;
            assert_eq!(
                vm.perft(&pos, depth),
                expected,
                "{} at depth {depth}",
                case.name
            );
        }
    }
}

#[test]
fn chess_matches_published_perft() {
    check_reference(5_000_000);
}

#[test]
#[ignore = "slow: cargo test --release -p tempo -- --ignored"]
fn chess_matches_published_perft_deeper() {
    check_reference(200_000_000);
}

/// A small deterministic random number generator, so every run plays the same games.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

fn sorted(mut v: Vec<String>) -> Vec<String> {
    v.sort();
    v
}

/// Plays random games with the interpreter and checks the VM's legal moves, check
/// status, and position after every move.
fn agrees_with_interpreter(name: &str, games: usize) {
    let program = load(name);
    let vm = Vm::new(&program).unwrap();
    let mut rng = Rng(0x7e3f_0b1d_55aa_9c21);
    let mut positions = 0;
    for game in 0..games {
        let mut pos = program.start_position();
        let mut fast = vm.start_position();
        for ply in 0..150 {
            let moves = program.legal_moves(&pos);
            let expected = sorted(moves.iter().map(|m| program.move_name(m)).collect());
            let got = sorted(
                vm.legal_moves(&fast)
                    .iter()
                    .map(|m| vm.move_name(m))
                    .collect(),
            );
            assert_eq!(got, expected, "{name}: game {game}, ply {ply}");
            assert_eq!(
                vm.in_check(&fast),
                program.in_check(&pos),
                "{name}: game {game}, ply {ply}"
            );
            positions += 1;
            if moves.is_empty() {
                break;
            }
            let special: Vec<usize> = (0..moves.len())
                .filter(|&i| moves[i].capture || moves[i].promotion.is_some())
                .collect();
            let i = if !special.is_empty() && rng.below(3) == 0 {
                special[rng.below(special.len())]
            } else {
                rng.below(moves.len())
            };
            let name_i = program.move_name(&moves[i]);
            let m = vm
                .legal_moves(&fast)
                .into_iter()
                .find(|m| vm.move_name(m) == name_i)
                .unwrap();
            pos = program.make(&pos, &moves[i]);
            fast = vm.make(&fast, &m);
            assert_eq!(fast, vm.position(&pos), "{name}: game {game}, ply {ply}");
        }
    }
    assert!(
        positions > games * 20,
        "{name}: only {positions} positions compared"
    );
}

#[test]
fn chess_agrees_with_interpreter() {
    agrees_with_interpreter("chess.tempo", 300);
}

#[test]
fn variants_agree_with_interpreter() {
    for name in ["king_of_the_hill.tempo", "antichess.tempo", "atomic.tempo"] {
        agrees_with_interpreter(name, 100);
    }
}
