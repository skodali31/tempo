//! FEN parsing, printing, and error messages.

use tempo_baseline::reference::POSITIONS;
use tempo_baseline::{Color, Piece, Position};

#[test]
fn reference_fens_round_trip() {
    for case in POSITIONS {
        let pos = Position::from_fen(case.fen).unwrap();
        assert_eq!(pos.to_fen(), case.fen, "{}", case.name);
    }
}

#[test]
fn start_position_contents() {
    let pos = Position::startpos();
    assert_eq!(pos.side_to_move(), Color::White);
    assert_eq!(pos.castling_rights(), 15);
    assert_eq!(pos.en_passant(), None);
    assert_eq!(pos.piece_at(4), Some((Color::White, Piece::King)));
    assert_eq!(pos.piece_at(59), Some((Color::Black, Piece::Queen)));
    assert_eq!(pos.occupied().count_ones(), 32);
}

#[test]
fn move_counters_are_optional() {
    let pos = Position::from_fen("4k3/8/8/8/8/8/8/4K3 w - -").unwrap();
    assert_eq!(pos.to_fen(), "4k3/8/8/8/8/8/8/4K3 w - - 0 1");
}

#[test]
fn en_passant_square_survives_double_push() {
    let mut pos = Position::startpos();
    let m = pos.parse_uci_move("e2e4").unwrap();
    pos.make_move(m);
    assert_eq!(
        pos.to_fen(),
        "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1"
    );
}

#[test]
fn bad_fens_give_specific_errors() {
    let cases = [
        ("8/8/8 w - - 0 1", "expected 8 ranks"),
        ("4k3/8/8/8/8/8/8/4K3", "expected 4 to 6 fields"),
        ("4k3/8/8/8/8/8/8/4K2 w - - 0 1", "rank 1 has 7 squares"),
        ("4k3/8/8/8/8/8/8/4K4 w - - 0 1", "more than 8 squares"),
        ("4k3/8/8/8/8/8/8/4X3 w - - 0 1", "unknown piece 'X'"),
        ("4k3/8/8/8/8/8/8/8 w - - 0 1", "White has 0 kings"),
        ("4k3/8/8/8/8/8/8/4K3 x - - 0 1", "side to move"),
        ("4k3/8/8/8/8/8/8/4K3 w K - 0 1", "castling right 'K'"),
        ("4k3/8/8/8/8/8/8/4K3 w Z - 0 1", "bad castling character"),
        ("4k3/8/8/8/8/8/8/4K3 w - e4 0 1", "wrong rank"),
        ("4k3/8/8/8/8/8/8/4K3 w - z9 0 1", "bad en passant square"),
        ("4k3/8/8/8/8/8/8/4K3 w - - x 1", "bad halfmove clock"),
        ("P3k3/8/8/8/8/8/8/4K3 w - - 0 1", "pawn on rank 8"),
        ("4k3/8/8/8/8/8/8/4K2r b - - 0 1", "not to move is in check"),
    ];
    for (fen, expected) in cases {
        let err = Position::from_fen(fen).expect_err(fen).to_string();
        assert!(
            err.contains(expected),
            "{fen}: got '{err}', wanted '{expected}'"
        );
    }
}
