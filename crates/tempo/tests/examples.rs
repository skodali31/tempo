//! The rules files in `examples/` must all compile, and compile to what they say.

use std::fs;
use std::path::Path;

use tempo::ast::Direction;
use tempo::check::{MoveMode, MoveShape, Side, WinRule};

fn example(name: &str) -> tempo::Rules {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name);
    let source = fs::read_to_string(&path).unwrap();
    tempo::compile(&source).unwrap_or_else(|errors| {
        let rendered: Vec<String> = errors.iter().map(|e| e.render(&source, name)).collect();
        panic!("{}", rendered.join("\n\n"))
    })
}

#[test]
fn chess() {
    let rules = example("chess.tempo");
    assert_eq!(
        (rules.name.as_str(), rules.width, rules.height),
        ("Chess", 8, 8)
    );
    let names: Vec<&str> = rules.pieces.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["pawn", "knight", "bishop", "rook", "queen", "king"]);

    let pawn = &rules.pieces[0];
    assert_eq!(pawn.moves.len(), 3);
    assert_eq!(pawn.moves[1].mode, MoveMode::Quiet);
    assert_eq!(pawn.moves[1].from_rank, Some(1));
    assert_eq!(
        pawn.moves[1].shape,
        MoveShape::Step {
            dirs: vec![Direction::Forward],
            distance: 2
        }
    );
    let promotion = pawn.promotion.as_ref().unwrap();
    assert_eq!(
        (promotion.rank, promotion.to.as_slice()),
        (7, &[4, 3, 2, 1][..])
    );

    assert!(rules.pieces[5].royal);
    assert_eq!(rules.setup[4], Some((Side::White, 5)));
    assert_eq!(rules.setup[59], Some((Side::Black, 4)));
    assert_eq!(rules.setup.iter().flatten().count(), 32);
    assert_eq!(rules.castles.len(), 2);
    assert!(rules.en_passant && !rules.forced_captures && rules.explosions.is_none());
    assert_eq!(rules.wins, [WinRule::Checkmate]);
}

#[test]
fn variants() {
    let koth = example("king_of_the_hill.tempo");
    assert!(matches!(&koth.wins[1], WinRule::Reaching { squares, piece: 5 } if squares.len() == 4));

    let anti = example("antichess.tempo");
    assert!(anti.forced_captures);
    assert!(anti.pieces.iter().all(|p| !p.royal));
    assert_eq!(anti.wins, [WinRule::NoMoves]);

    let atomic = example("atomic.tempo");
    let explosions = atomic.explosions.unwrap();
    assert_eq!(
        (explosions.radius, explosions.spare.as_slice()),
        (1, &[0][..])
    );
    assert_eq!(atomic.wins, [WinRule::Checkmate, WinRule::Capturing(5)]);

    let hillside = example("hillside_scramble.tempo");
    assert_eq!((hillside.width, hillside.height), (8, 7));
    assert_eq!(hillside.pieces.len(), 7);
    assert!(hillside.forced_captures && hillside.castles.is_empty());
    assert!(
        matches!(&hillside.wins[1], WinRule::Reaching { squares, piece: 6 } if squares.len() == 2)
    );
}
