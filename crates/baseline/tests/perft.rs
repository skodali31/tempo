//! Perft against the published counts, plus property tests on make/unmake and mirroring.

use tempo_baseline::Position;
use tempo_baseline::reference::POSITIONS;

/// Depths up to this many nodes run on every `cargo test`; the rest are `--ignored`.
const FAST_NODE_LIMIT: u64 = 5_000_000;

fn check_reference(max_nodes: u64) {
    for case in POSITIONS {
        let mut pos = Position::from_fen(case.fen).unwrap();
        for (i, &expected) in case.nodes.iter().enumerate() {
            if expected > max_nodes {
                break;
            }
            let depth = i as u32 + 1;
            assert_eq!(pos.perft(depth), expected, "{} at depth {depth}", case.name);
        }
    }
}

#[test]
fn reference_positions_shallow() {
    check_reference(FAST_NODE_LIMIT);
}

#[test]
#[ignore = "slow: cargo test --release -- --ignored"]
fn reference_positions_full() {
    check_reference(u64::MAX);
}

#[test]
fn mirrored_positions_give_identical_counts() {
    for case in POSITIONS {
        let mut pos = Position::from_fen(case.fen).unwrap();
        let mut mirrored = pos.mirror();
        assert_eq!(mirrored.mirror(), pos, "{}: mirror twice", case.name);
        for depth in 1..=3 {
            assert_eq!(
                mirrored.perft(depth),
                pos.perft(depth),
                "{} at depth {depth}",
                case.name
            );
        }
    }
}

/// Walks the move tree and checks that every unmake restores the exact position and that
/// every reached position survives a FEN round trip.
fn walk(pos: &mut Position, depth: u32) {
    if depth == 0 {
        return;
    }
    for &m in pos.legal_moves().iter() {
        let before = pos.clone();
        let undo = pos.make_move(m);
        let fen = pos.to_fen();
        assert_eq!(Position::from_fen(&fen).unwrap(), *pos, "after {m}: {fen}");
        walk(pos, depth - 1);
        pos.unmake_move(m, undo);
        assert_eq!(*pos, before, "unmake {m} from {}", before.to_fen());
    }
}

#[test]
fn make_unmake_restores_every_position() {
    for case in POSITIONS {
        walk(&mut Position::from_fen(case.fen).unwrap(), 3);
    }
}

#[test]
fn check_detection() {
    let pos = Position::from_fen("4k3/8/8/8/8/8/8/4KR2 b - - 0 1").unwrap();
    assert!(!pos.in_check());
    let pos = Position::from_fen("4k3/8/8/8/8/8/8/4R1K1 b - - 0 1").unwrap();
    assert!(pos.in_check());
}

#[test]
fn checkmate_and_stalemate_have_no_moves() {
    // Fool's mate.
    let mut mate =
        Position::from_fen("rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3")
            .unwrap();
    assert!(mate.in_check());
    assert!(mate.legal_moves().is_empty());

    let mut stalemate = Position::from_fen("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1").unwrap();
    assert!(!stalemate.in_check());
    assert!(stalemate.legal_moves().is_empty());
}

#[test]
fn uci_moves_parse_only_when_legal() {
    let mut pos = Position::startpos();
    let m = pos.parse_uci_move("e2e4").unwrap();
    assert_eq!(m.to_string(), "e2e4");
    assert!(pos.parse_uci_move("e2e5").is_none());
    assert!(pos.parse_uci_move("e1g1").is_none());
}
