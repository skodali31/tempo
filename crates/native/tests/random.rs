//! Random games from the fuzzer, compiled to Rust at build time, must produce exactly the
//! simple mode's moves: the same perft counts from the start, and the same legal moves,
//! check status, and positions through random games.

use tempo::Program;
use tempo_fuzz::{COMPILED_FIRST_SEED, Rng, random_rules};

macro_rules! check {
    ($($game:ident = $n:literal),* $(,)?) => {$(
        mod $game {
            use super::*;
            use tempo_native::random::$game as game;

            fn convert(program: &Program, pos: &tempo::interp::Position) -> game::Position {
                let squares = program.width as usize * program.height as usize;
                let cells: Vec<Option<(u8, u8)>> = (0..squares)
                    .map(|sq| pos.at(sq as u8).map(|(s, p)| (s.index() as u8, p)))
                    .collect();
                game::Position::from_cells(
                    &cells,
                    pos.side_to_move().index() as u8,
                    pos.castling_rights(),
                    pos.en_passant(),
                )
            }

            #[test]
            fn agrees_with_simple_mode() {
                let seed = COMPILED_FIRST_SEED + $n;
                let source = random_rules(seed, 64);
                let program = tempo::load(&source).unwrap();
                let start = program.start_position();
                assert_eq!(game::start_position(), convert(&program, &start), "{source}");
                for depth in 1..=3 {
                    let expected = program.perft(&start, depth);
                    let got = game::perft(&game::start_position(), depth);
                    assert_eq!(got, expected, "perft {depth}\n{source}");
                }
                let mut rng = Rng::new(seed);
                for game in 0..20 {
                    let mut pos = start;
                    let mut fast = game::start_position();
                    for ply in 0..80 {
                        let at = format!("game {game}, ply {ply}\n{source}");
                        assert_eq!(fast, convert(&program, &pos), "{at}");
                        let moves = program.legal_moves(&pos);
                        let generated = game::legal_moves(&fast);
                        let mut expected: Vec<String> =
                            moves.iter().map(|m| program.move_name(m)).collect();
                        let mut got: Vec<String> =
                            generated.iter().map(game::move_name).collect();
                        expected.sort();
                        got.sort();
                        assert_eq!(got, expected, "{at}");
                        assert_eq!(game::in_check(&fast), program.in_check(&pos), "{at}");
                        if moves.is_empty() {
                            break;
                        }
                        let i = rng.below(moves.len());
                        let name = program.move_name(&moves[i]);
                        let m = generated.iter().find(|m| game::move_name(m) == name).unwrap();
                        pos = program.make(&pos, &moves[i]);
                        fast = game::make(&fast, m);
                    }
                }
            }
        }
    )*};
}

include!(concat!(env!("OUT_DIR"), "/random_tests.rs"));
