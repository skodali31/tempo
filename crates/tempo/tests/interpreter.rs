//! The interpreter running `examples/chess.tempo` must match standard chess exactly:
//! the published perft counts, and the hand-written engine's legal moves in every
//! position of many random games.

use std::fs;
use std::path::Path;

use tempo::Program;
use tempo_baseline::Position as Baseline;
use tempo_baseline::reference::POSITIONS;

fn load(name: &str) -> Program {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name);
    tempo::load(&fs::read_to_string(path).unwrap()).unwrap()
}

fn check_reference(max_nodes: u64) {
    let chess = load("chess.tempo");
    for case in POSITIONS {
        let pos = chess.position_from_fen(case.fen).unwrap();
        for (i, &expected) in case.nodes.iter().enumerate() {
            if expected > max_nodes {
                break;
            }
            let depth = i as u32 + 1;
            assert_eq!(
                chess.perft(&pos, depth),
                expected,
                "{} at depth {depth}",
                case.name
            );
        }
    }
}

#[test]
fn chess_matches_published_perft() {
    check_reference(500_000);
}

#[test]
#[ignore = "slow: cargo test --release -p tempo -- --ignored"]
fn chess_matches_published_perft_deeper() {
    check_reference(20_000_000);
}

#[test]
fn start_position_from_setup_equals_start_fen() {
    let chess = load("chess.tempo");
    let fen = chess.position_from_fen(Baseline::START_FEN).unwrap();
    assert_eq!(chess.start_position(), fen);
    assert_eq!(chess.perft(&chess.start_position(), 3), 8_902);
}

/// A small deterministic random number generator, so the test needs no dependencies
/// and every run plays the same games.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

fn sorted_names(names: impl Iterator<Item = String>) -> Vec<String> {
    let mut v: Vec<String> = names.collect();
    v.sort();
    v
}

#[test]
fn chess_agrees_with_hand_written_engine_on_random_games() {
    let chess = load("chess.tempo");
    let mut rng = Rng(0x5eed_1234_abcd_ef01);
    let mut positions = 0;
    for game in 0..300 {
        let mut baseline = Baseline::startpos();
        let mut pos = chess.start_position();
        for ply in 0..120 {
            let expected = sorted_names(baseline.legal_moves().iter().map(|m| m.to_string()));
            let moves = chess.legal_moves(&pos);
            let got = sorted_names(moves.iter().map(|m| chess.move_name(m)));
            assert_eq!(
                got,
                expected,
                "game {game}, ply {ply}, position {}",
                baseline.to_fen()
            );
            positions += 1;
            if moves.is_empty() {
                break;
            }
            // Prefer captures and promotions sometimes, so rare moves come up more.
            let special: Vec<usize> = (0..moves.len())
                .filter(|&i| moves[i].capture || moves[i].promotion.is_some())
                .collect();
            let i = if !special.is_empty() && rng.below(3) == 0 {
                special[rng.below(special.len())]
            } else {
                rng.below(moves.len())
            };
            let name = chess.move_name(&moves[i]);
            let m = baseline.parse_uci_move(&name).unwrap();
            baseline.make_move(m);
            pos = chess.make(&pos, &moves[i]);
        }
    }
    assert!(positions > 10_000, "only {positions} positions compared");
}

#[test]
fn variants_share_chess_moves_at_the_start() {
    for name in ["king_of_the_hill.tempo", "atomic.tempo", "antichess.tempo"] {
        let game = load(name);
        assert_eq!(game.legal_moves(&game.start_position()).len(), 20, "{name}");
    }
}
