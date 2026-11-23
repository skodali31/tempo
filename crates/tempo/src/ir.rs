//! The shared intermediate representation (IR) that every backend runs.
//!
//! Lowering turns each piece's moves into a flat list of atoms. An atom is one vector
//! (dx, dy) plus how far it reaches:
//!
//! - `Leap`: jump straight to from + v, over anything in between.
//! - `Ride`: from + v, from + 2v, ... until blocked (or `max` squares).
//! - `Run`: exactly from + distance * v, with every square in between empty.
//!
//! Directions are already expanded ("orthogonal" becomes four atoms) and a knight's
//! `leap (1, 2)` becomes its eight jumps, so a backend never needs to know about
//! direction names. Vectors are written for White; Black flips `dy`.

use crate::ast::DrawDef;
use crate::check::{CastleRule, Explosions, MoveMode, MoveShape, Rules, Side, WinRule};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Leap,
    Ride { max: u8 },
    Run { distance: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Atom {
    pub dx: i8,
    pub dy: i8,
    pub reach: Reach,
    pub mode: MoveMode,
    /// Only from this rank, counted from the mover's side (0-based).
    pub from_rank: Option<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PieceIr {
    pub name: String,
    pub symbol: char,
    pub royal: bool,
    pub atoms: Vec<Atom>,
    /// Promotion rank (from the mover's side, 0-based) and the pieces it can become.
    pub promotion: Option<(u8, Vec<usize>)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub name: String,
    pub width: u8,
    pub height: u8,
    pub pieces: Vec<PieceIr>,
    pub setup: Vec<Option<(Side, usize)>>,
    pub castles: Vec<CastleRule>,
    pub en_passant: bool,
    pub forced_captures: bool,
    pub explosions: Option<Explosions>,
    pub wins: Vec<WinRule>,
    pub draws: Vec<DrawDef>,
}

/// All sign and axis swaps of a (dx, dy) jump, without duplicates.
fn leap_vectors(dx: u8, dy: u8) -> Vec<(i8, i8)> {
    let (a, b) = (dx as i8, dy as i8);
    let mut out = Vec::new();
    for (x, y) in [(a, b), (b, a)] {
        for (sx, sy) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let v = (x * sx, y * sy);
            if !out.contains(&v) {
                out.push(v);
            }
        }
    }
    out
}

pub fn lower(rules: &Rules) -> Program {
    let pieces = rules
        .pieces
        .iter()
        .map(|p| {
            let mut atoms: Vec<Atom> = Vec::new();
            for m in &p.moves {
                let (vectors, reach): (Vec<(i8, i8)>, Reach) = match &m.shape {
                    MoveShape::Leap { dx, dy } => (leap_vectors(*dx, *dy), Reach::Leap),
                    MoveShape::Step { dirs, distance } => (
                        dirs.iter().flat_map(|d| d.vectors()).copied().collect(),
                        if *distance == 1 {
                            Reach::Leap
                        } else {
                            Reach::Run {
                                distance: *distance,
                            }
                        },
                    ),
                    MoveShape::Slide { dirs, limit } => (
                        dirs.iter().flat_map(|d| d.vectors()).copied().collect(),
                        Reach::Ride {
                            max: limit.unwrap_or(u8::MAX),
                        },
                    ),
                };
                for (dx, dy) in vectors {
                    let atom = Atom {
                        dx,
                        dy,
                        reach,
                        mode: m.mode,
                        from_rank: m.from_rank,
                    };
                    if !atoms.contains(&atom) {
                        atoms.push(atom);
                    }
                }
            }
            PieceIr {
                name: p.name.clone(),
                symbol: p.symbol,
                royal: p.royal,
                atoms,
                promotion: p.promotion.as_ref().map(|pr| (pr.rank, pr.to.clone())),
            }
        })
        .collect();
    Program {
        name: rules.name.clone(),
        width: rules.width,
        height: rules.height,
        pieces,
        setup: rules.setup.clone(),
        castles: rules.castles.clone(),
        en_passant: rules.en_passant,
        forced_captures: rules.forced_captures,
        explosions: rules.explosions.clone(),
        wins: rules.wins.clone(),
        draws: rules.draws.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaps_expand_to_all_symmetries() {
        assert_eq!(leap_vectors(1, 2).len(), 8);
        assert_eq!(leap_vectors(1, 1).len(), 4);
        assert_eq!(leap_vectors(0, 1).len(), 4);
        assert_eq!(leap_vectors(2, 2).len(), 4);
    }
}
