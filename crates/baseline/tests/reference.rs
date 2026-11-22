//! Sanity checks on the reference table itself, before any move generator exists.

use tempo_baseline::reference::POSITIONS;

#[test]
fn fens_have_six_fields_and_eight_ranks() {
    for case in POSITIONS {
        let fields: Vec<&str> = case.fen.split(' ').collect();
        assert_eq!(fields.len(), 6, "{}: {}", case.name, case.fen);
        let ranks: Vec<&str> = fields[0].split('/').collect();
        assert_eq!(ranks.len(), 8, "{}", case.name);
        for rank in ranks {
            let width: u32 = rank.chars().map(|c| c.to_digit(10).unwrap_or(1)).sum();
            assert_eq!(width, 8, "{}: rank {rank}", case.name);
        }
        assert!(matches!(fields[1], "w" | "b"), "{}", case.name);
    }
}

#[test]
fn node_counts_grow_with_depth() {
    for case in POSITIONS {
        assert!(!case.nodes.is_empty(), "{}", case.name);
        assert!(
            case.nodes.windows(2).all(|w| w[0] < w[1]),
            "{}: {:?}",
            case.name,
            case.nodes
        );
    }
}

#[test]
fn names_are_unique() {
    let mut names: Vec<&str> = POSITIONS.iter().map(|c| c.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), POSITIONS.len());
}
