//! The syntax tree: what the rules file says, before any checking.
//!
//! Every name, number, and square keeps its `Span`, so later checks can point at the
//! exact place a problem comes from.

use crate::diagnostic::Span;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spanned<T> {
    pub node: T,
    pub span: Span,
}

impl<T> Spanned<T> {
    pub fn new(node: T, span: Span) -> Spanned<T> {
        Spanned { node, span }
    }
}

/// A square as (file, rank), both 0-based: a1 is (0, 0).
pub type Square = (u8, u8);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub items: Vec<Item>,
}

/// One top-level line or block. `span` covers its keyword.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub kind: ItemKind,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ItemKind {
    Game(Spanned<String>),
    Board {
        width: Spanned<u32>,
        height: Spanned<u32>,
    },
    Piece(PieceDef),
    Setup(Spanned<String>),
    Castle(CastleDef),
    Rule(RuleDef),
    Win(WinDef),
    Draw(DrawDef),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PieceDef {
    pub name: Spanned<String>,
    pub symbol: Spanned<String>,
    pub body: Vec<Spanned<PieceStmt>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PieceStmt {
    Move(MoveDef),
    Royal,
    Promote {
        rank: Spanned<u32>,
        to: Vec<Spanned<String>>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MoveDef {
    pub shape: Shape,
    /// `quiet`: only onto empty squares.
    pub quiet: Option<Span>,
    /// `capture`: only onto enemy pieces.
    pub capture: Option<Span>,
    /// `from rank N`: only from that rank, counted from the mover's own side.
    pub from_rank: Option<Spanned<u32>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Exactly `distance` squares (default 1) in a straight line; squares in between
    /// must be empty.
    Step {
        dirs: Vec<Spanned<Direction>>,
        distance: Option<Spanned<u32>>,
    },
    /// Any number of squares (up to `limit`) until blocked.
    Slide {
        dirs: Vec<Spanned<Direction>>,
        limit: Option<Spanned<u32>>,
    },
    /// A jump of (dx, dy) in every mirrored and rotated form, over any pieces.
    Leap { dx: Spanned<u32>, dy: Spanned<u32> },
}

/// Directions are relative to the moving side: White's forward is Black's backward.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    Orthogonal,
    Diagonal,
    All,
    Forward,
    Backward,
    Sideways,
    ForwardDiagonal,
    BackwardDiagonal,
}

impl Direction {
    pub const NAMES: [&str; 8] = [
        "orthogonal",
        "diagonal",
        "all",
        "forward",
        "backward",
        "sideways",
        "forward-diagonal",
        "backward-diagonal",
    ];

    const ALL: [Direction; 8] = [
        Direction::Orthogonal,
        Direction::Diagonal,
        Direction::All,
        Direction::Forward,
        Direction::Backward,
        Direction::Sideways,
        Direction::ForwardDiagonal,
        Direction::BackwardDiagonal,
    ];

    pub fn from_name(name: &str) -> Option<Direction> {
        Direction::NAMES
            .iter()
            .position(|&n| n == name)
            .map(|i| Direction::ALL[i])
    }

    /// The (file, rank) steps this direction covers, for White. Black flips the rank.
    pub fn vectors(self) -> &'static [(i8, i8)] {
        match self {
            Direction::Orthogonal => &[(0, 1), (1, 0), (0, -1), (-1, 0)],
            Direction::Diagonal => &[(1, 1), (1, -1), (-1, -1), (-1, 1)],
            Direction::All => &[
                (0, 1),
                (1, 1),
                (1, 0),
                (1, -1),
                (0, -1),
                (-1, -1),
                (-1, 0),
                (-1, 1),
            ],
            Direction::Forward => &[(0, 1)],
            Direction::Backward => &[(0, -1)],
            Direction::Sideways => &[(1, 0), (-1, 0)],
            Direction::ForwardDiagonal => &[(1, 1), (-1, 1)],
            Direction::BackwardDiagonal => &[(1, -1), (-1, -1)],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CastleDef {
    pub name: Spanned<String>,
    pub king_from: Spanned<Square>,
    pub king_to: Spanned<Square>,
    pub rook_from: Spanned<Square>,
    pub rook_to: Spanned<Square>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuleDef {
    EnPassant,
    ForcedCaptures,
    Explosions {
        radius: Option<Spanned<u32>>,
        spare: Vec<Spanned<String>>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WinDef {
    Checkmate,
    NoMoves,
    Capturing(Spanned<String>),
    Reaching {
        squares: Vec<Spanned<Square>>,
        piece: Spanned<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DrawDef {
    Stalemate,
    /// The same position, with the same player to move, a third time.
    Repetition,
    /// Fifty moves by each player with no capture and no move by a piece that promotes.
    FiftyMoves,
}
