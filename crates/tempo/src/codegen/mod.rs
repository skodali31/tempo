//! The third mode: turns a program into Rust source code.
//!
//! The generated file stands on its own (it needs nothing from Tempo) and uses
//! bitboards: one 64-bit number per kind of piece, one bit per square. Everything the
//! interpreter and VM work out while running is decided here, ahead of time:
//!
//! - Each piece's jumps become a lookup table of target squares for every square, and
//!   jumps that share a mode are merged, so a knight's eight jumps are one lookup.
//! - Each slide direction becomes a table of rays, cut short at the first piece in the way.
//! - Each piece and side gets its own straight-line code with nothing left to decide at
//!   run time: no loops over atoms, no checks of which way Black moves.
//! - Attack checks look outward from the target square, with one test per kind of line
//!   and the pieces that attack along it combined into one mask.
//!
//! The rest (making moves, castling, legality, perft) is the same for every game and
//! comes from `runtime.rs`, pasted in as text.
//!
//! Generated code needs a board of at most 64 squares, so each bitboard fits in a `u64`.

use std::collections::HashMap;
use std::fmt::Write;

use crate::check::{MoveMode, Side, WinRule};
use crate::ir::{Program, Reach};

const RUNTIME: &str = include_str!("runtime.rs");

/// The largest board generated code supports.
pub const MAX_SQUARES: usize = 64;

/// Generates Rust source for `program`. Include the result as a module; it starts with
/// a comment saying how.
pub fn generate(program: &Program) -> Result<String, String> {
    let squares = program.width as usize * program.height as usize;
    if squares > MAX_SQUARES {
        return Err(format!(
            "generated code needs at most {MAX_SQUARES} squares, but this board has {squares}"
        ));
    }
    if program.pieces.len() > 64 {
        return Err(format!(
            "generated code supports at most 64 kinds of piece, found {}",
            program.pieces.len()
        ));
    }
    let mut g = Gen {
        p: program,
        w: program.width as i32,
        h: program.height as i32,
        n: squares,
        tables: String::new(),
        names: HashMap::new(),
    };
    Ok(g.file())
}

/// A vector already flipped for the side that moves along it.
type Vector = (i32, i32);

/// Moves merge into one group when they share a mode and a starting rank.
type GroupKey = (MoveMode, Option<u8>);

struct Gen<'a> {
    p: &'a Program,
    w: i32,
    h: i32,
    n: usize,
    /// Source for every lookup table, each written once however often it's used.
    tables: String,
    names: HashMap<Vec<u64>, String>,
}

/// How a group of moves reaches its targets, with its table names.
enum Shape {
    Leap {
        table: String,
    },
    Ride {
        table: String,
        positive: bool,
    },
    Run {
        target: String,
        path: String,
        passed: Option<i32>,
    },
}

/// One attack check: pieces in `attackers` capture onto the target along `shape`.
struct Probe {
    shape: Shape,
    rank: Option<u8>,
    attackers: Vec<usize>,
}

fn side_name(side: Side) -> &'static str {
    match side {
        Side::White => "white",
        Side::Black => "black",
    }
}

impl Gen<'_> {
    fn square(&self, file: i32, rank: i32) -> Option<usize> {
        ((0..self.w).contains(&file) && (0..self.h).contains(&rank))
            .then(|| (rank * self.w + file) as usize)
    }

    fn coords(&self, sq: usize) -> (i32, i32) {
        (sq as i32 % self.w, sq as i32 / self.w)
    }

    fn vector(&self, dx: i8, dy: i8, side: Side) -> Vector {
        let dy = if side == Side::White { dy } else { -dy };
        (dx as i32, dy as i32)
    }

    /// Names a table, writing it out the first time it's seen.
    fn table(&mut self, t: Vec<u64>) -> String {
        if let Some(name) = self.names.get(&t) {
            return name.clone();
        }
        let name = format!("T{}", self.names.len());
        let _ = write!(self.tables, "static {name}: [u64; SQUARES] = [");
        for (i, v) in t.iter().enumerate() {
            if i % 4 == 0 {
                self.tables.push_str("\n   ");
            }
            let _ = write!(self.tables, " {v:#018x},");
        }
        self.tables.push_str("\n];\n\n");
        self.names.insert(t, name.clone());
        name
    }

    fn per_square(&self, f: impl Fn(i32, i32) -> u64) -> Vec<u64> {
        (0..self.n)
            .map(|sq| {
                let (x, y) = self.coords(sq);
                f(x, y)
            })
            .collect()
    }

    fn bit(&self, file: i32, rank: i32) -> u64 {
        self.square(file, rank).map_or(0, |s| 1 << s)
    }

    fn leap_table(&mut self, vectors: &[Vector]) -> String {
        let t = self.per_square(|x, y| {
            vectors
                .iter()
                .map(|&(dx, dy)| self.bit(x + dx, y + dy))
                .fold(0, |a, b| a | b)
        });
        self.table(t)
    }

    fn ray_table(&mut self, (dx, dy): Vector, max: u8) -> String {
        let t = self.per_square(|x, y| {
            let mut bits = 0;
            for k in 1..=max as i32 {
                match self.square(x + dx * k, y + dy * k) {
                    Some(s) => bits |= 1 << s,
                    None => break,
                }
            }
            bits
        });
        self.table(t)
    }

    /// The target of a run and the squares it passes, both empty where it leaves the board.
    fn run_tables(&mut self, (dx, dy): Vector, distance: u8) -> (String, String) {
        let d = distance as i32;
        let on_board =
            |x: i32, y: i32| (1..=d).all(|k| self.square(x + dx * k, y + dy * k).is_some());
        let target = self.per_square(|x, y| {
            if on_board(x, y) {
                self.bit(x + dx * d, y + dy * d)
            } else {
                0
            }
        });
        let path = self.per_square(|x, y| {
            if on_board(x, y) {
                (1..d)
                    .map(|k| self.bit(x + dx * k, y + dy * k))
                    .fold(0, |a, b| a | b)
            } else {
                0
            }
        });
        (self.table(target), self.table(path))
    }

    fn rank_mask(&self, rank: u8, side: Side) -> u64 {
        let r = match side {
            Side::White => rank as i32,
            Side::Black => self.h - 1 - rank as i32,
        };
        (0..self.w).map(|f| self.bit(f, r)).fold(0, |a, b| a | b)
    }

    fn offset(&self, (dx, dy): Vector) -> i32 {
        dy * self.w + dx
    }

    fn all_squares(&self) -> u64 {
        if self.n == 64 {
            u64::MAX
        } else {
            (1 << self.n) - 1
        }
    }

    fn file(&mut self) -> String {
        let mut out = String::new();
        let p = self.p;
        let _ = writeln!(
            out,
            "// Generated by tempo from \"{}\". Don't edit this file: change the rules file and
// generate it again. It needs nothing but the standard library. Include it as a module
// with `#[allow(dead_code)] mod game;`, since not every game uses every helper.
",
            p.name.replace('"', "'")
        );
        let symbols: Vec<String> = p.pieces.iter().map(|x| format!("{:?}", x.symbol)).collect();
        let royal = p
            .pieces
            .iter()
            .enumerate()
            .filter(|(_, x)| x.royal)
            .fold(0u64, |m, (i, _)| m | 1 << i);
        let _ = writeln!(
            out,
            "pub const NAME: &str = {:?};
pub const WIDTH: u8 = {};
pub const HEIGHT: u8 = {};
pub const SQUARES: usize = {};
pub const PIECES: usize = {};
pub const SYMBOLS: [char; PIECES] = [{}];
/// Royal kinds of piece, one bit each.
const ROYAL: u64 = {royal:#x};
const ALL: u64 = {:#x};
/// Whether a player who can capture must.
const FORCED_CAPTURES: bool = {};
/// Whether the same move can come up twice and must be merged.
const REPEATS: bool = {};
",
            p.name,
            p.width,
            p.height,
            self.n,
            p.pieces.len(),
            symbols.join(", "),
            self.all_squares(),
            p.forced_captures,
            p.repeats,
        );
        self.castles(&mut out);
        self.wins(&mut out);
        self.explosions(&mut out);
        self.start(&mut out);
        for side in [Side::White, Side::Black] {
            self.moves(&mut out, side);
        }
        for side in [Side::White, Side::Black] {
            self.attacks(&mut out, side);
        }
        out.push_str(RUNTIME);
        out.push_str(
            "\n// ---------------------------------------------------------------------------------------\n\
             // Lookup tables\n\
             // ---------------------------------------------------------------------------------------\n\n",
        );
        out.push_str(&self.tables);
        out
    }

    fn castles(&self, out: &mut String) {
        let p = self.p;
        let mut kept = vec![u32::MAX; self.n];
        let mut entries = Vec::new();
        for (i, c) in p.castles.iter().enumerate() {
            let per_side: Vec<String> = [Side::White, Side::Black]
                .into_iter()
                .map(|side| {
                    let sq = |(f, r): (u8, u8)| {
                        let r = if side == Side::White {
                            r as i32
                        } else {
                            self.h - 1 - r as i32
                        };
                        (r * self.w + f as i32) as usize
                    };
                    let [kf, kt, rf, rt] = [c.king_from, c.king_to, c.rook_from, c.rook_to].map(sq);
                    let span =
                        |a: usize, b: usize| (a.min(b)..=a.max(b)).fold(0u64, |m, s| m | 1 << s);
                    let empty = (span(kf, kt) | span(rf, rt)) & !(1 << kf) & !(1 << rf);
                    for s in [kf, rf] {
                        kept[s] &= !(1 << (2 * i + side.index()));
                    }
                    format!(
                        "Castle {{ king_from: {kf}, king_to: {kt}, rook_from: {rf}, rook_to: {rt}, \
                         empty: {empty:#x}, safe: {:#x} }}",
                        span(kf, kt)
                    )
                })
                .collect();
            entries.push(format!(
                "    [\n        {},\n        {},\n    ],\n",
                per_side[0], per_side[1]
            ));
        }
        let _ = writeln!(
            out,
            "const CASTLES: [[Castle; 2]; {}] = [\n{}];\n",
            p.castles.len(),
            entries.concat()
        );
        let kept: Vec<String> = kept.iter().map(|k| format!("{k:#x}")).collect();
        let _ = writeln!(
            out,
            "/// Castling rights kept after a move from or to each square.
const RIGHTS_KEPT: [u32; SQUARES] = [{}];
",
            kept.join(", ")
        );
    }

    fn wins(&self, out: &mut String) {
        let mut extinction = 0u64;
        let mut goals = Vec::new();
        for rule in &self.p.wins {
            match rule {
                WinRule::Capturing(piece) => extinction |= 1 << piece,
                WinRule::Reaching { squares, piece } => {
                    let [white, black] = [Side::White, Side::Black].map(|side| {
                        squares.iter().fold(0u64, |m, &(f, r)| {
                            let r = if side == Side::White {
                                r as i32
                            } else {
                                self.h - 1 - r as i32
                            };
                            m | 1 << (r * self.w + f as i32)
                        })
                    });
                    goals.push(format!("({piece}, [{white:#x}, {black:#x}])"));
                }
                WinRule::Checkmate | WinRule::NoMoves => {}
            }
        }
        let _ = writeln!(
            out,
            "/// Kinds of piece (a bit each) whose loss ends the game.
const EXTINCTION: u64 = {extinction:#x};
/// Pieces that win by reaching a square, with the squares for each side.
const GOALS: [(usize, [u64; 2]); {}] = [{}];
",
            goals.len(),
            goals.join(", ")
        );
    }

    fn explosions(&mut self, out: &mut String) {
        let (blast, spare) = match &self.p.explosions {
            Some(ex) => {
                let r = ex.radius as i32;
                let t = self.per_square(|x, y| {
                    let mut m = 0;
                    for ny in y - r..=y + r {
                        for nx in x - r..=x + r {
                            if (nx, ny) != (x, y) {
                                m |= self.bit(nx, ny);
                            }
                        }
                    }
                    m
                });
                let spare = ex.spare.iter().fold(0u64, |m, &p| m | 1 << p);
                (self.table(t), spare)
            }
            None => ("[0; SQUARES]".to_string(), 0),
        };
        let _ = writeln!(
            out,
            "/// Whether every capture sets off an explosion.
const EXPLOSIONS: bool = {};
/// Kinds of piece (a bit each) that survive an explosion next to them.
const SPARE: u64 = {spare:#x};
/// The squares around each square that a capture there blows up.
static BLAST: &[u64; SQUARES] = &{blast};
",
            self.p.explosions.is_some()
        );
    }

    fn start(&self, out: &mut String) {
        let p = self.p;
        let start = p.start_position();
        let mut sides = [0u64; 2];
        let mut pieces = vec![0u64; p.pieces.len()];
        for sq in 0..self.n {
            if let Some((s, piece)) = start.at(sq as u8) {
                sides[s.index()] |= 1 << sq;
                pieces[piece as usize] |= 1 << sq;
            }
        }
        let pieces: Vec<String> = pieces.iter().map(|b| format!("{b:#x}")).collect();
        let _ = writeln!(
            out,
            "pub const START: Position = Position {{
    sides: [{:#x}, {:#x}],
    pieces: [{}],
    side: 0,
    castling: {:#x},
    ep_square: NONE,
    ep_captured: NONE,
    ep_piece: NONE,
}};
",
            sides[0],
            sides[1],
            pieces.join(", "),
            start.castling,
        );
    }

    /// The move generator for `side`: a block of straight-line code per piece.
    fn moves(&mut self, out: &mut String, side: Side) {
        let s = side.index();
        let _ = writeln!(
            out,
            "fn moves_{}(pos: &Position, out: &mut Vec<Move>) {{
    let us = pos.sides[{s}];
    let them = pos.sides[{}];
    let occupied = us | them;
    let empty = ALL & !occupied;
    let ep = if pos.ep_square == NONE {{ 0 }} else {{ 1u64 << pos.ep_square }};",
            side_name(side),
            1 - s
        );
        let mut uses_ep = false;
        for piece in 0..self.p.pieces.len() {
            let body = self.piece_moves(side, piece, &mut uses_ep);
            if body.is_empty() {
                continue;
            }
            let _ = writeln!(
                out,
                "    // {}
    let mut bb = pos.pieces[{piece}] & us;
    while bb != 0 {{
        let from = bb.trailing_zeros() as usize;
        bb &= bb - 1;
{body}    }}",
                self.p.pieces[piece].name
            );
        }
        if !uses_ep {
            out.push_str("    let _ = (ep, empty);\n");
        }
        out.push_str("}\n\n");
    }

    fn piece_moves(&mut self, side: Side, piece: usize, uses_ep: &mut bool) -> String {
        let p = self.p;
        let pr = &p.pieces[piece];
        // Merge jumps that share a mode and starting rank into one table.
        let mut leaps: Vec<(GroupKey, Vec<Vector>)> = Vec::new();
        let mut groups: Vec<(MoveMode, Option<u8>, Shape)> = Vec::new();
        for a in &pr.atoms {
            let v = self.vector(a.dx, a.dy, side);
            match a.reach {
                Reach::Leap => match leaps.iter_mut().find(|(k, _)| *k == (a.mode, a.from_rank)) {
                    Some((_, vs)) => vs.push(v),
                    None => leaps.push(((a.mode, a.from_rank), vec![v])),
                },
                Reach::Ride { max } => {
                    let table = self.ray_table(v, max);
                    let positive = self.offset(v) > 0;
                    groups.push((a.mode, a.from_rank, Shape::Ride { table, positive }));
                }
                Reach::Run { distance } => {
                    let (target, path) = self.run_tables(v, distance);
                    let passed = (distance == 2 && p.en_passant && a.mode == MoveMode::Quiet)
                        .then(|| self.offset(v));
                    groups.push((
                        a.mode,
                        a.from_rank,
                        Shape::Run {
                            target,
                            path,
                            passed,
                        },
                    ));
                }
            }
        }
        let mut all: Vec<(MoveMode, Option<u8>, Shape)> = leaps
            .into_iter()
            .map(|((mode, rank), vs)| {
                (
                    mode,
                    rank,
                    Shape::Leap {
                        table: self.leap_table(&vs),
                    },
                )
            })
            .collect();
        all.extend(groups);

        let add = match &pr.promotion {
            Some((rank, targets)) => {
                let list: Vec<String> = targets.iter().map(|t| t.to_string()).collect();
                format!(
                    ", {:#x}, &[{}]",
                    self.rank_mask(*rank, side),
                    list.join(", ")
                )
            }
            None => String::new(),
        };
        let call = |targets: &str, kind: &str, extra: &str, passed: &str| {
            if add.is_empty() {
                format!("add(out, from, {targets}, {piece}, {kind}, {extra}, {passed});")
            } else {
                format!(
                    "add_promoting(out, from, {targets}, {piece}, {kind}, {extra}, {passed}{add});"
                )
            }
        };

        let mut body = String::new();
        for (mode, rank, shape) in all {
            let mut lines = Vec::new();
            let mut passed = "NONE".to_string();
            let reach = match &shape {
                Shape::Leap { table } => format!("{table}[from]"),
                Shape::Ride { table, positive } => {
                    format!("ride(&{table}, from, occupied, {positive})")
                }
                Shape::Run {
                    target,
                    passed: pass,
                    ..
                } => {
                    if let Some(off) = pass {
                        passed = format!("(from as i32 + {off}) as u8");
                    }
                    format!("{target}[from]")
                }
            };
            lines.push(format!("let reach = {reach};"));
            if mode != MoveMode::Capture {
                lines.push(call("reach & empty", "QUIET", "NONE", &passed));
            }
            if mode != MoveMode::Quiet {
                lines.push(call("reach & them", "CAPTURE", "NONE", "NONE"));
            }
            if mode == MoveMode::Capture {
                // En passant: a capture-only move onto the passed square, by the same
                // kind of piece that made the two-square step.
                *uses_ep = true;
                lines.push(format!(
                    "if pos.ep_piece == {piece} {{ {} }}",
                    call(
                        "reach & ep & empty",
                        "EN_PASSANT",
                        "pos.ep_captured",
                        "NONE"
                    )
                ));
            }
            let mut conds = Vec::new();
            if let Some(r) = rank {
                conds.push(format!(
                    "{:#x} & (1u64 << from) != 0",
                    self.rank_mask(r, side)
                ));
            }
            if let Shape::Run { path, .. } = &shape {
                conds.push(format!("{path}[from] & occupied == 0"));
            }
            if conds.is_empty() {
                for l in lines {
                    let _ = writeln!(body, "        {l}");
                }
            } else {
                let _ = writeln!(body, "        if {} {{", conds.join(" && "));
                for l in lines {
                    let _ = writeln!(body, "            {l}");
                }
                body.push_str("        }\n");
            }
        }
        body
    }

    /// Attack checks for pieces of side `by`: a full one, and one limited to lines
    /// through given squares.
    fn attacks(&mut self, out: &mut String, by: Side) {
        let p = self.p;
        let mut probes: Vec<Probe> = Vec::new();
        // Each jump back from the target, with its starting rank and the pieces that make it.
        let mut jumps: Vec<(Vector, Option<u8>, Vec<usize>)> = Vec::new();
        for (i, piece) in p.pieces.iter().enumerate() {
            // With explosions, a royal piece never captures: it would blow itself up.
            if piece.royal && p.explosions.is_some() {
                continue;
            }
            for a in piece.atoms.iter().filter(|a| a.mode != MoveMode::Quiet) {
                // Look from the target back toward where the attacker would stand.
                let (dx, dy) = self.vector(a.dx, a.dy, by);
                let back = (-dx, -dy);
                let shape = match a.reach {
                    Reach::Leap => {
                        match jumps
                            .iter_mut()
                            .find(|(v, r, _)| *v == back && *r == a.from_rank)
                        {
                            Some((_, _, pieces)) if !pieces.contains(&i) => pieces.push(i),
                            Some(_) => {}
                            None => jumps.push((back, a.from_rank, vec![i])),
                        }
                        continue;
                    }
                    Reach::Ride { max } => Shape::Ride {
                        table: self.ray_table(back, max),
                        positive: self.offset(back) > 0,
                    },
                    Reach::Run { distance } => {
                        let (target, path) = self.run_tables(back, distance);
                        Shape::Run {
                            target,
                            path,
                            passed: None,
                        }
                    }
                };
                let key = shape_key(&shape);
                match probes
                    .iter_mut()
                    .find(|q| shape_key(&q.shape) == key && q.rank == a.from_rank)
                {
                    Some(q) if !q.attackers.contains(&i) => q.attackers.push(i),
                    Some(_) => {}
                    None => probes.push(Probe {
                        shape,
                        rank: a.from_rank,
                        attackers: vec![i],
                    }),
                }
            }
        }
        // Jumps made by the same pieces from the same rank share one table, so a knight's
        // eight jumps are a single test.
        let mut jump_groups: Vec<(Vec<usize>, Option<u8>, Vec<Vector>)> = Vec::new();
        for (v, rank, mut pieces) in jumps {
            pieces.sort_unstable();
            match jump_groups
                .iter_mut()
                .find(|(p, r, _)| *p == pieces && *r == rank)
            {
                Some((_, _, vs)) => vs.push(v),
                None => jump_groups.push((pieces, rank, vec![v])),
            }
        }
        for (attackers, rank, vectors) in jump_groups {
            let table = self.leap_table(&vectors);
            probes.insert(
                0,
                Probe {
                    shape: Shape::Leap { table },
                    rank,
                    attackers,
                },
            );
        }
        let name = side_name(by);
        let s = by.index();
        let mut full = String::new();
        let mut through = String::new();
        for q in &probes {
            let mut attackers = q
                .attackers
                .iter()
                .map(|a| format!("pos.pieces[{a}]"))
                .collect::<Vec<_>>()
                .join(" | ");
            if q.attackers.len() > 1 {
                attackers = format!("({attackers})");
            }
            let mut mask = format!("{attackers} & by");
            if let Some(r) = q.rank {
                mask = format!("{mask} & {:#x}", self.rank_mask(r, by));
            }
            match &q.shape {
                Shape::Leap { table } => {
                    let _ = writeln!(
                        full,
                        "    if {table}[sq] & {mask} != 0 {{\n        return true;\n    }}"
                    );
                }
                Shape::Ride { table, positive } => {
                    let test = format!("ride(&{table}, sq, occupied, {positive}) & {mask} != 0");
                    let _ = writeln!(full, "    if {test} {{\n        return true;\n    }}");
                    let _ = writeln!(
                        through,
                        "    if {table}[sq] & through != 0 && {test} {{\n        return true;\n    }}"
                    );
                }
                Shape::Run { target, path, .. } => {
                    let test = format!("{path}[sq] & occupied == 0 && {target}[sq] & {mask} != 0");
                    let _ = writeln!(full, "    if {test} {{\n        return true;\n    }}");
                    let _ = writeln!(
                        through,
                        "    if {path}[sq] & through != 0 && {test} {{\n        return true;\n    }}"
                    );
                }
            }
        }
        let header = |suffix: &str, extra: &str, body: &str| {
            let uses_occupied = body.contains("occupied");
            let uses_by = body.contains("& by");
            let mut s_ = format!(
                "fn attacked_by_{name}{suffix}(pos: &Position, sq: usize{extra}) -> bool {{\n"
            );
            if uses_by {
                s_.push_str(&format!("    let by = pos.sides[{s}];\n"));
            }
            if uses_occupied {
                s_.push_str("    let occupied = pos.sides[0] | pos.sides[1];\n");
            }
            if body.is_empty() {
                s_.push_str(if extra.is_empty() {
                    "    let _ = (pos, sq);\n"
                } else {
                    "    let _ = (pos, sq, through);\n"
                });
            }
            s_.push_str(body);
            s_.push_str("    false\n}\n\n");
            s_
        };
        out.push_str(&header("", "", &full));
        out.push_str(&header("_through", ", through: u64", &through));
    }
}

/// Identifies a shape by its tables, so probes with the same line merge.
fn shape_key(shape: &Shape) -> String {
    match shape {
        Shape::Leap { table } => format!("leap {table}"),
        Shape::Ride { table, .. } => format!("ride {table}"),
        Shape::Run { target, path, .. } => format!("run {target} {path}"),
    }
}
