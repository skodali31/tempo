//! The generated code must produce exactly the interpreter's moves: the published perft
//! counts for chess, and the same legal moves, check status, and resulting position as
//! the interpreter in every position of random games, for chess and the variants.

use std::fs;
use std::path::Path;

use tempo::Program;
use tempo_baseline::reference::POSITIONS;
use tempo_native::{antichess, atomic, chess, hillside_scramble, king_of_the_hill};

fn load(name: &str) -> Program {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name);
    tempo::load(&fs::read_to_string(path).unwrap()).unwrap()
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

/// Defines, for one generated game module, a conversion from interpreter positions and
/// a random-game comparison against the interpreter.
macro_rules! compare {
    ($game:ident, $convert:ident, $agrees:ident) => {
        fn $convert(program: &Program, pos: &tempo::interp::Position) -> $game::Position {
            let squares = program.width as usize * program.height as usize;
            let cells: Vec<Option<(u8, u8)>> = (0..squares)
                .map(|sq| pos.at(sq as u8).map(|(s, p)| (s.index() as u8, p)))
                .collect();
            $game::Position::from_cells(
                &cells,
                pos.side_to_move().index() as u8,
                pos.castling_rights(),
                pos.en_passant(),
            )
        }

        fn $agrees(file: &str, games: usize) {
            let program = load(file);
            let mut rng = Rng(0x2c9a_41f7_d00d_6b13);
            let mut positions = 0;
            for game in 0..games {
                let mut pos = program.start_position();
                let mut fast = $game::start_position();
                assert_eq!(fast, $convert(&program, &pos), "{file}: start position");
                for ply in 0..150 {
                    let moves = program.legal_moves(&pos);
                    let mut expected: Vec<String> =
                        moves.iter().map(|m| program.move_name(m)).collect();
                    let generated = $game::legal_moves(&fast);
                    let mut got: Vec<String> = generated.iter().map($game::move_name).collect();
                    expected.sort();
                    got.sort();
                    assert_eq!(got, expected, "{file}: game {game}, ply {ply}");
                    assert_eq!(
                        $game::in_check(&fast),
                        program.in_check(&pos),
                        "{file}: game {game}, ply {ply}"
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
                    let name = program.move_name(&moves[i]);
                    let m = generated
                        .iter()
                        .find(|m| $game::move_name(m) == name)
                        .unwrap();
                    pos = program.make(&pos, &moves[i]);
                    fast = $game::make(&fast, m);
                    assert_eq!(
                        fast,
                        $convert(&program, &pos),
                        "{file}: game {game}, ply {ply}"
                    );
                }
            }
            assert!(
                positions > games * 20,
                "{file}: only {positions} positions compared"
            );
        }
    };
}

compare!(chess, chess_position, chess_agrees);
compare!(king_of_the_hill, koth_position, koth_agrees);
compare!(antichess, antichess_position, antichess_agrees);
compare!(atomic, atomic_position, atomic_agrees);
compare!(hillside_scramble, hillside_position, hillside_agrees);

fn check_reference(max_nodes: u64) {
    let program = load("chess.tempo");
    for case in POSITIONS {
        let pos = chess_position(&program, &program.position_from_fen(case.fen).unwrap());
        for (i, &expected) in case.nodes.iter().enumerate() {
            if expected > max_nodes {
                break;
            }
            let depth = i as u32 + 1;
            assert_eq!(
                chess::perft(&pos, depth),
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
#[ignore = "slow: cargo test --release -p tempo-native -- --ignored"]
fn chess_matches_published_perft_deeper() {
    check_reference(200_000_000);
}

#[test]
fn chess_agrees_with_interpreter() {
    chess_agrees("chess.tempo", 300);
}

#[test]
fn variants_agree_with_interpreter() {
    koth_agrees("king_of_the_hill.tempo", 100);
    antichess_agrees("antichess.tempo", 100);
    atomic_agrees("atomic.tempo", 100);
    hillside_agrees("hillside_scramble.tempo", 100);
}

#[test]
fn antichess_matches_published_perft() {
    let start = antichess::start_position();
    for (i, &expected) in [20, 400, 8_067, 153_299, 2_732_672].iter().enumerate() {
        let depth = i as u32 + 1;
        assert_eq!(antichess::perft(&start, depth), expected, "depth {depth}");
    }
}

#[test]
fn atomic_matches_published_perft() {
    let start = atomic::start_position();
    for (i, &expected) in [20, 400, 8_902, 197_326, 4_864_979].iter().enumerate() {
        let depth = i as u32 + 1;
        assert_eq!(atomic::perft(&start, depth), expected, "depth {depth}");
    }
    let program = load("atomic.tempo");
    for (fen, expected) in [
        (
            "rn2kb1r/1pp1p2p/p2q1pp1/3P4/2P3b1/4PN2/PP3PPP/R2QKB1R b KQkq - 0 1",
            1_434_825,
        ),
        (
            "rn1qkb1r/p5pp/2p5/3p4/N3P3/5P2/PPP4P/R1BQK3 w Qkq - 0 1",
            714_499,
        ),
    ] {
        let pos = atomic_position(&program, &program.position_from_fen(fen).unwrap());
        assert_eq!(atomic::perft(&pos, 4), expected, "{fen}");
    }
}

#[test]
fn atomic_kings_side_by_side_are_never_in_check() {
    let program = load("atomic.tempo");
    let fen = "8/8/8/8/3kK2r/8/8/8 w - - 0 1";
    let pos = atomic_position(&program, &program.position_from_fen(fen).unwrap());
    assert!(!atomic::in_check(&pos));
    assert_eq!(atomic::legal_moves(&pos).len(), 6);
}

#[test]
fn hillside_scramble_ends_when_a_king_reaches_d4_or_e4() {
    let program = load("hillside_scramble.tempo");
    let fen = "zclwklcz/pppssppp/8/3K4/8/PPPSSPPP/ZCLW1LCZ b - - 0 1";
    let pos = hillside_position(&program, &program.position_from_fen(fen).unwrap());
    assert!(hillside_scramble::game_over(&pos));
    assert!(hillside_scramble::legal_moves(&pos).is_empty());
}

#[test]
fn king_of_the_hill_ends_when_a_king_reaches_the_center() {
    let program = load("king_of_the_hill.tempo");
    let fen = "rnbqkbnr/pppppppp/8/8/4K3/8/PPPPPPPP/RNBQ1BNR b kq - 0 1";
    let pos = koth_position(&program, &program.position_from_fen(fen).unwrap());
    assert!(king_of_the_hill::game_over(&pos));
    assert!(king_of_the_hill::legal_moves(&pos).is_empty());
}

#[test]
fn generated_start_matches_setup() {
    assert_eq!(chess::perft(&chess::start_position(), 4), 197_281);
    assert_eq!(chess::NAME, "Chess");
}
