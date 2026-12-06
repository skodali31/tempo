//! The computer opponent: sensible piece values, and the obvious moves in the obvious
//! positions, for chess and for variants it was never told about.

use std::fs;
use std::path::Path;

use tempo::Program;
use tempo::search::Search;

fn load(name: &str) -> Program {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name);
    tempo::load(&fs::read_to_string(path).unwrap()).unwrap()
}

fn best(program: &Program, fen: &str, depth: u32) -> String {
    let pos = program.position_from_fen(fen).unwrap();
    let found = Search::new(program).best_move(&pos, depth).unwrap();
    program.move_name(&found.best)
}

#[test]
fn piece_values_come_out_in_the_usual_order() {
    let program = load("chess.tempo");
    let search = Search::new(&program);
    let value = |name: &str| {
        let i = program.pieces.iter().position(|p| p.name == name).unwrap();
        search.values()[i]
    };
    assert_eq!(value("pawn"), 100);
    assert!(value("pawn") < value("knight"));
    assert!(value("knight") < value("bishop"));
    assert!(value("bishop") < value("rook"));
    assert!(value("rook") < value("queen"));
    assert_eq!(value("king"), 0);
}

#[test]
fn takes_a_free_queen() {
    let program = load("chess.tempo");
    assert_eq!(
        best(&program, "4k3/8/8/3q4/8/8/3R4/4K3 w - - 0 1", 2),
        "d2d5"
    );
}

#[test]
fn does_not_take_a_defended_pawn_with_the_queen() {
    let program = load("chess.tempo");
    // The pawn on d5 is guarded by the one on e6.
    let mv = best(&program, "4k3/8/4p3/3p4/8/8/3Q4/4K3 w - - 0 1", 2);
    assert_ne!(mv, "d2d5");
}

#[test]
fn finds_mate_in_one() {
    let program = load("chess.tempo");
    // Back-rank mate: the rook goes to a8.
    assert_eq!(
        best(&program, "6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", 2),
        "a1a8"
    );
}

#[test]
fn finds_mate_in_two() {
    let program = load("chess.tempo");
    // Two rooks walk the king down: Rb7 then Ra8 mate (or the mirror).
    let pos = "k7/8/8/8/8/8/1R6/R5K1 w - - 0 1";
    let program_pos = program.position_from_fen(pos).unwrap();
    let found = Search::new(&program).best_move(&program_pos, 4).unwrap();
    assert!(
        found.score > 900_000,
        "should see a forced mate, scored {}",
        found.score
    );
}

#[test]
fn walks_the_king_onto_the_hill() {
    let program = load("king_of_the_hill.tempo");
    // The white king is one step from e4 and nothing stops it.
    assert_eq!(best(&program, "k7/8/8/8/8/4K3/8/8 w - - 0 1", 1), "e3e4");
}

#[test]
fn gives_material_away_in_antichess() {
    let program = load("antichess.tempo");
    // White has a pawn and Black a knight. In antichess you win by getting rid of
    // everything, so having less is good.
    let pos = program
        .position_from_fen("8/8/8/2n5/8/1P6/8/8 w - - 0 1")
        .unwrap();
    let mut search = Search::new(&program);
    let found = search.best_move(&pos, 2).unwrap();
    assert!(
        found.score > 0,
        "losing pieces is good here, scored {}",
        found.score
    );
}

#[test]
fn a_node_budget_still_returns_a_legal_move() {
    let program = load("chess.tempo");
    let pos = program.start_position();
    let found = Search::new(&program)
        .max_nodes(500)
        .best_move(&pos, 10)
        .unwrap();
    assert!(program.legal_moves(&pos).contains(&found.best));
    assert!(found.depth < 10);
}

#[test]
#[ignore = "prints timings; run with --release -- --ignored --nocapture"]
fn timings() {
    for name in [
        "chess.tempo",
        "atomic.tempo",
        "antichess.tempo",
        "king_of_the_hill.tempo",
    ] {
        let program = load(name);
        let pos = program.start_position();
        let mut search = Search::new(&program);
        println!("{name}: values {:?}", search.values());
        for depth in 1..=5 {
            let t = std::time::Instant::now();
            let f = search.best_move(&pos, depth).unwrap();
            println!(
                "  depth {depth}: {} score {} nodes {} in {:?}",
                program.move_name(&f.best),
                f.score,
                f.nodes,
                t.elapsed()
            );
        }
    }
}

#[test]
fn a_losing_side_heads_for_a_repetition() {
    let program = load("chess.tempo");
    // Black is a queen down. The king stepping to g8 brings back a position from earlier
    // in the game, which the rules count towards a draw, so that's Black's best hope.
    let earlier = program
        .position_from_fen("6k1/8/8/8/8/8/8/KQ6 w - - 0 1")
        .unwrap();
    let now = program
        .position_from_fen("7k/8/8/8/8/8/8/KQ6 b - - 0 1")
        .unwrap();
    let found = Search::new(&program)
        .history(&[earlier, now])
        .best_move(&now, 1)
        .unwrap();
    assert_eq!(program.move_name(&found.best), "h8g8");
    assert_eq!(found.score, 0);
}

#[test]
fn noise_varies_the_moves_but_keeps_them_legal() {
    let program = load("chess.tempo");
    let pos = program.start_position();
    let legal = program.legal_moves(&pos);
    let mut chosen = std::collections::HashSet::new();
    for seed in 0..20 {
        let found = Search::new(&program)
            .noise(40, seed)
            .best_move(&pos, 1)
            .unwrap();
        assert!(legal.contains(&found.best));
        chosen.insert(program.move_name(&found.best));
    }
    assert!(chosen.len() > 1, "always played {chosen:?}");
}
