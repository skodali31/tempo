//! The faster mode: a small virtual machine that runs compiled move instructions.
//!
//! The interpreter re-reads the IR atoms for every move it generates, works out each
//! target square with bounds checks, and finds attacks by scanning the whole board. The
//! VM does that work once, when the program is compiled:
//!
//! - **A padded board.** The board gets a border of off-board cells wide enough for the
//!   longest jump, so "is this square on the board?" becomes a single array read, and a
//!   direction becomes one number added to the square index.
//! - **Instructions per piece and side.** Each piece's atoms become a flat list of
//!   instructions with Black's directions already flipped and every offset precomputed.
//! - **Attacks traced backwards.** To ask whether a square is attacked, the VM looks out
//!   from that square along each capturing direction, once per direction rather than once
//!   per enemy piece, checking whether the piece it finds can make that capture.
//! - **Legality without copying.** Each candidate move is tried on one scratch board and
//!   taken back. When the king isn't in check and another piece moves, only the one line
//!   from the king through the square it left can open, so only that line is checked.
//! - **Tables for the rest.** Castling rights lost on each square, promotion ranks, and
//!   the squares each castling move must find empty are all looked up, not computed.
//!
//! The VM must produce exactly the interpreter's moves; the tests check that.

use crate::check::{MoveMode, Side, WinRule};
use crate::interp;
use crate::ir::{Program, Reach};

/// A square on the padded board.
pub type Sq = u16;

const EMPTY: u8 = 0;
const OFF: u8 = 0x80;
const BLACK: u8 = 0x40;
const NONE: u8 = u8::MAX;

/// The most piece types the VM supports, so a set of them fits in a `u64`.
pub const MAX_PIECES: usize = 62;

fn cell(side: Side, piece: u8) -> u8 {
    (piece + 1) | if side == Side::Black { BLACK } else { 0 }
}

/// The piece on a cell that holds one of `side`'s pieces.
fn own_piece(c: u8, side: Side) -> Option<u8> {
    let tag = if side == Side::Black { BLACK } else { 0 };
    (c != EMPTY && c & (OFF | BLACK) == tag).then(|| (c & 0x3F) - 1)
}

/// Lists each move once, as in [`Program::merge_repeats`].
fn merge_repeats(moves: &mut Vec<Move>) {
    fn rank(m: &Move) -> u8 {
        match m.kind {
            MoveKind::EnPassant { .. } => 3,
            MoveKind::Castle { .. } => 2,
            MoveKind::Normal => m.passed.is_some() as u8,
        }
    }
    let mut i = 0;
    while i < moves.len() {
        let m = moves[i];
        match moves[..i]
            .iter()
            .position(|k| (k.from, k.to, k.promotion) == (m.from, m.to, m.promotion))
        {
            Some(j) => {
                if rank(&m) > rank(&moves[j]) {
                    moves[j] = m;
                }
                moves.remove(i);
            }
            None => i += 1,
        }
    }
}

/// One move-generation instruction. `off` is the step added to the square index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    /// Skip the next instruction unless the piece stands on `rank` (from its own side).
    OnRank {
        rank: u8,
    },
    Leap {
        off: i16,
        mode: MoveMode,
    },
    Ride {
        off: i16,
        max: u8,
        mode: MoveMode,
    },
    /// Exactly `dist` steps, all squares before the last empty. A quiet two-step run
    /// leaves the square it passed capturable en passant when `ep` is set.
    Run {
        off: i16,
        dist: u8,
        mode: MoveMode,
        ep: bool,
    },
}

/// One attack probe: look from the target along `off` for a piece in `pieces`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Probe {
    off: i16,
    reach: Reach,
    /// Piece types (a bit each) that capture this way.
    pieces: u64,
    /// The attacker must stand on this rank (from its own side), or `NONE`.
    rank: u8,
}

#[derive(Clone, Debug)]
struct CastleSquares {
    king_from: Sq,
    king_to: Sq,
    rook_from: Sq,
    rook_to: Sq,
    /// Squares that must be empty: everything either piece crosses, except where they start.
    empty: Vec<Sq>,
    /// Squares the king stands on or crosses, which must not be attacked.
    safe: Vec<Sq>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveKind {
    Normal,
    EnPassant { captured: Sq },
    Castle { index: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub from: Sq,
    pub to: Sq,
    pub piece: u8,
    pub promotion: Option<u8>,
    pub capture: bool,
    pub kind: MoveKind,
    pub passed: Option<Sq>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct EnPassant {
    square: Sq,
    captured: Sq,
    piece: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Position {
    cells: Vec<u8>,
    side: Side,
    castling: u32,
    ep: Option<EnPassant>,
}

impl Position {
    pub fn side_to_move(&self) -> Side {
        self.side
    }
}

/// A program compiled for the VM.
#[derive(Clone, Debug)]
pub struct Vm {
    program: Program,
    /// Padded board width and the border size.
    stride: i32,
    pad: i32,
    /// The playable squares, in board order.
    squares: Vec<Sq>,
    /// Padded square to board square (`rank * width + file`), or `NONE` for the border.
    board_square: Vec<u8>,
    /// Rank of each padded square counted from each side's own edge.
    rank: [Vec<u8>; 2],
    /// Instructions for each side and piece: `code[side][piece]`.
    code: [Vec<Vec<Op>>; 2],
    /// Attack probes for each attacking side.
    probes: [Vec<Probe>; 2],
    /// For each side, indexed by `square - target + lines_bias`: the line probes (a bit
    /// each) whose line from the target could pass that square.
    lines: [Vec<u64>; 2],
    lines_bias: i32,
    royal: u64,
    castles: Vec<[CastleSquares; 2]>,
    /// Castling rights kept after a move from or to each square.
    rights_kept: Vec<u32>,
    /// Starting board with every border cell marked.
    empty_board: Vec<u8>,
    /// Kinds of piece (a bit each) whose loss ends the game.
    extinction: u64,
    /// Pieces that win by reaching a square, with the squares for each side.
    goals: Vec<(u8, [Vec<Sq>; 2])>,
    /// With explosions: for each square, the board squares around it that a capture
    /// there blows up, and the kinds of piece (a bit each) that survive the blast.
    blast: Vec<Vec<Sq>>,
    spare: u64,
}

impl Vm {
    pub fn new(program: &Program) -> Result<Vm, String> {
        if program.pieces.len() > MAX_PIECES {
            return Err(format!(
                "the VM supports at most {MAX_PIECES} kinds of piece, found {}",
                program.pieces.len()
            ));
        }
        let (w, h) = (program.width as i32, program.height as i32);
        // The border must hold the longest jump, and at least one cell for rides.
        let pad = program
            .pieces
            .iter()
            .flat_map(|p| &p.atoms)
            .map(|a| {
                let reach = match a.reach {
                    Reach::Leap | Reach::Ride { .. } => 1,
                    Reach::Run { distance } => distance as i32,
                };
                (a.dx as i32).abs().max((a.dy as i32).abs()) * reach
            })
            .max()
            .unwrap_or(1)
            .max(1);
        let stride = w + 2 * pad;
        let cells = (stride * (h + 2 * pad)) as usize;
        let mut vm = Vm {
            program: program.clone(),
            stride,
            pad,
            squares: Vec::new(),
            board_square: vec![NONE; cells],
            rank: [vec![NONE; cells], vec![NONE; cells]],
            code: [Vec::new(), Vec::new()],
            probes: [Vec::new(), Vec::new()],
            lines: [Vec::new(), Vec::new()],
            lines_bias: cells as i32,
            royal: 0,
            castles: Vec::new(),
            rights_kept: vec![u32::MAX; cells],
            empty_board: vec![OFF; cells],
            extinction: 0,
            goals: Vec::new(),
            blast: Vec::new(),
            spare: 0,
        };
        for r in 0..h {
            for f in 0..w {
                let sq = vm.padded(f, r);
                vm.squares.push(sq);
                vm.board_square[sq as usize] = (r * w + f) as u8;
                vm.rank[0][sq as usize] = r as u8;
                vm.rank[1][sq as usize] = (h - 1 - r) as u8;
                vm.empty_board[sq as usize] = EMPTY;
            }
        }
        vm.compile_moves();
        vm.compile_probes();
        vm.compile_castles();
        vm.compile_wins();
        vm.compile_explosions();
        Ok(vm)
    }

    fn padded(&self, file: i32, rank: i32) -> Sq {
        ((rank + self.pad) * self.stride + file + self.pad) as Sq
    }

    fn offset(&self, dx: i8, dy: i8, side: Side) -> i16 {
        let dy = if side == Side::White { dy } else { -dy };
        (dy as i32 * self.stride + dx as i32) as i16
    }

    fn compile_moves(&mut self) {
        for side in [Side::White, Side::Black] {
            let code = self
                .program
                .pieces
                .iter()
                .map(|p| {
                    let mut ops = Vec::new();
                    for a in &p.atoms {
                        if let Some(rank) = a.from_rank {
                            ops.push(Op::OnRank { rank });
                        }
                        let off = self.offset(a.dx, a.dy, side);
                        let mode = a.mode;
                        ops.push(match a.reach {
                            Reach::Leap => Op::Leap { off, mode },
                            Reach::Ride { max } => Op::Ride { off, max, mode },
                            Reach::Run { distance } => Op::Run {
                                off,
                                dist: distance,
                                mode,
                                ep: distance == 2
                                    && self.program.en_passant
                                    && mode == MoveMode::Quiet,
                            },
                        });
                    }
                    ops
                })
                .collect();
            self.code[side.index()] = code;
        }
    }

    fn compile_probes(&mut self) {
        for (i, p) in self.program.pieces.iter().enumerate() {
            if p.royal {
                self.royal |= 1 << i;
            }
        }
        for by in [Side::White, Side::Black] {
            let mut probes: Vec<Probe> = Vec::new();
            for (i, p) in self.program.pieces.iter().enumerate() {
                // With explosions, a royal piece never captures: it would blow itself up.
                if p.royal && self.program.explosions.is_some() {
                    continue;
                }
                for a in p.atoms.iter().filter(|a| a.mode != MoveMode::Quiet) {
                    // Look from the target back toward where the attacker would stand.
                    let off = -self.offset(a.dx, a.dy, by);
                    let rank = a.from_rank.unwrap_or(NONE);
                    match probes
                        .iter_mut()
                        .find(|q| q.off == off && q.reach == a.reach && q.rank == rank)
                    {
                        Some(q) => q.pieces |= 1 << i,
                        None => probes.push(Probe {
                            off,
                            reach: a.reach,
                            pieces: 1 << i,
                            rank,
                        }),
                    }
                }
            }
            // Every distance along each line, out to its full reach. Some wrap around
            // the board edge; that only costs a wasted look, never a wrong answer. With
            // more than 64 probes the table isn't used.
            let bias = self.lines_bias;
            let mut lines = vec![0u64; 2 * bias as usize + 1];
            for (i, q) in probes.iter().enumerate() {
                let steps = match q.reach {
                    Reach::Leap => continue,
                    Reach::Ride { max } => max as i32,
                    Reach::Run { distance } => distance as i32 - 1,
                };
                for k in 1..=steps {
                    let d = q.off as i32 * k;
                    if d.abs() > bias {
                        break;
                    }
                    if i < 64 {
                        lines[(d + bias) as usize] |= 1 << i;
                    }
                }
            }
            self.probes[by.index()] = probes;
            self.lines[by.index()] = lines;
        }
    }

    fn compile_castles(&mut self) {
        let castles = self.program.castles.clone();
        for (i, c) in castles.iter().enumerate() {
            let squares = [Side::White, Side::Black].map(|side| {
                let sq = |(file, rank): (u8, u8)| {
                    let rank = match side {
                        Side::White => rank,
                        Side::Black => self.program.height - 1 - rank,
                    };
                    self.padded(file as i32, rank as i32)
                };
                let [kf, kt, rf, rt] = [c.king_from, c.king_to, c.rook_from, c.rook_to].map(sq);
                // Castling squares share a rank, so a span is a run of neighbouring cells.
                let span = |a: Sq, b: Sq| a.min(b)..=a.max(b);
                let empty = span(kf, kt)
                    .chain(span(rf, rt))
                    .filter(|&s| s != kf && s != rf)
                    .collect();
                let safe = span(kf, kt).collect();
                for s in [kf, rf] {
                    self.rights_kept[s as usize] &= !(1 << (2 * i + side.index()));
                }
                CastleSquares {
                    king_from: kf,
                    king_to: kt,
                    rook_from: rf,
                    rook_to: rt,
                    empty,
                    safe,
                }
            });
            self.castles.push(squares);
        }
    }

    fn compile_wins(&mut self) {
        for rule in self.program.wins.clone() {
            match rule {
                WinRule::Capturing(piece) => self.extinction |= 1 << piece,
                WinRule::Reaching { squares, piece } => {
                    let goal = [Side::White, Side::Black].map(|side| {
                        squares
                            .iter()
                            .map(|&(file, rank)| {
                                let rank = match side {
                                    Side::White => rank,
                                    Side::Black => self.program.height - 1 - rank,
                                };
                                self.padded(file as i32, rank as i32)
                            })
                            .collect()
                    });
                    self.goals.push((piece as u8, goal));
                }
                WinRule::Checkmate | WinRule::NoMoves => {}
            }
        }
    }

    fn compile_explosions(&mut self) {
        let Some(ex) = self.program.explosions.clone() else {
            return;
        };
        let (w, h, r) = (
            self.program.width as i32,
            self.program.height as i32,
            ex.radius as i32,
        );
        self.blast = vec![Vec::new(); self.board_square.len()];
        for y in 0..h {
            for x in 0..w {
                let around = (y - r..=y + r)
                    .flat_map(|ny| (x - r..=x + r).map(move |nx| (nx, ny)))
                    .filter(|&(nx, ny)| {
                        (nx, ny) != (x, y) && (0..w).contains(&nx) && (0..h).contains(&ny)
                    })
                    .map(|(nx, ny)| self.padded(nx, ny))
                    .collect();
                let sq = self.padded(x, y);
                self.blast[sq as usize] = around;
            }
        }
        self.spare = ex.spare.iter().fold(0, |m, &p| m | 1 << p);
    }

    fn explodes(&self, m: &Move) -> bool {
        m.capture && !self.blast.is_empty()
    }

    /// Whether a win rule other than checkmate or running out of moves has ended the
    /// game, as in [`Program::game_over`].
    pub fn game_over(&self, pos: &Position) -> bool {
        if self.extinction != 0 {
            let mut present = 0u64;
            for &sq in &self.squares {
                if let Some(p) = own_piece(pos.cells[sq as usize], pos.side) {
                    present |= 1 << p;
                }
            }
            if self.extinction & !present != 0 {
                return true;
            }
        }
        self.goals.iter().any(|(piece, squares)| {
            [Side::White, Side::Black].iter().any(|&side| {
                squares[side.index()]
                    .iter()
                    .any(|&sq| own_piece(pos.cells[sq as usize], side) == Some(*piece))
            })
        })
    }

    pub fn program(&self) -> &Program {
        &self.program
    }

    /// Converts an interpreter position.
    pub fn position(&self, pos: &interp::Position) -> Position {
        let mut cells = self.empty_board.clone();
        for &sq in &self.squares {
            let board = self.board_square[sq as usize];
            if let Some((side, piece)) = pos.cells[board as usize] {
                cells[sq as usize] = cell(side, piece);
            }
        }
        let to_padded = |s: interp::Sq| self.squares[s as usize];
        Position {
            cells,
            side: pos.side,
            castling: pos.castling,
            ep: pos.ep.map(|ep| EnPassant {
                square: to_padded(ep.square),
                captured: to_padded(ep.captured),
                piece: ep.piece,
            }),
        }
    }

    pub fn start_position(&self) -> Position {
        self.position(&self.program.start_position())
    }

    pub fn position_from_fen(&self, fen: &str) -> Result<Position, String> {
        self.program
            .position_from_fen(fen)
            .map(|p| self.position(&p))
    }

    pub fn square_name(&self, sq: Sq) -> String {
        self.program
            .square_name(self.board_square[sq as usize] as interp::Sq)
    }

    pub fn move_name(&self, m: &Move) -> String {
        let mut s = format!("{}{}", self.square_name(m.from), self.square_name(m.to));
        if let Some(p) = m.promotion {
            s.push(self.program.pieces[p as usize].symbol.to_ascii_lowercase());
        }
        s
    }

    /// Whether any piece of side `by` could capture on `target`. With explosions, a
    /// capture that would blow up one of `by`'s own royal pieces doesn't count.
    pub fn is_attacked(&self, pos: &Position, target: Sq, by: Side) -> bool {
        !self.blast_hits_royal(pos, target, by)
            && self.probes[by.index()]
                .iter()
                .any(|probe| self.probe_hits(pos, target, by, probe))
    }

    /// Whether a capture on `target` would blow up a royal piece of `by`.
    fn blast_hits_royal(&self, pos: &Position, target: Sq, by: Side) -> bool {
        !self.blast.is_empty()
            && self.blast[target as usize].iter().any(|&sq| {
                own_piece(pos.cells[sq as usize], by)
                    .is_some_and(|p| self.royal & !self.spare & (1 << p) != 0)
            })
    }

    /// Like [`Vm::is_attacked`], but only along lines from `target` that pass `through`:
    /// the attacks that emptying that square could open.
    fn attacked_through(&self, pos: &Position, target: Sq, by: Side, through: Sq) -> bool {
        let probes = &self.probes[by.index()];
        if probes.len() > 64 {
            return self.is_attacked(pos, target, by);
        }
        if self.blast_hits_royal(pos, target, by) {
            return false;
        }
        let d = through as i32 - target as i32 + self.lines_bias;
        let mut lines = self.lines[by.index()][d as usize];
        while lines != 0 {
            let i = lines.trailing_zeros() as usize;
            lines &= lines - 1;
            if self.probe_hits(pos, target, by, &probes[i]) {
                return true;
            }
        }
        false
    }

    /// Whether looking from `target` along `probe` finds a piece of `by` that captures
    /// that way.
    #[inline(always)]
    fn probe_hits(&self, pos: &Position, target: Sq, by: Side, probe: &Probe) -> bool {
        let cells = &pos.cells;
        let found = |at: i32| {
            own_piece(cells[at as usize], by).is_some_and(|p| {
                probe.pieces & (1 << p) != 0
                    && (probe.rank == NONE || self.rank[by.index()][at as usize] == probe.rank)
            })
        };
        let (t, off) = (target as i32, probe.off as i32);
        match probe.reach {
            Reach::Leap => found(t + off),
            Reach::Ride { max } => {
                let mut at = t;
                for _ in 0..max {
                    at += off;
                    if cells[at as usize] != EMPTY {
                        return found(at);
                    }
                }
                false
            }
            Reach::Run { distance } => {
                let d = distance as i32;
                (1..d).all(|k| cells[(t + off * k) as usize] == EMPTY) && found(t + off * d)
            }
        }
    }

    fn royal_attacked(&self, pos: &Position, side: Side) -> bool {
        self.squares.iter().any(|&sq| {
            own_piece(pos.cells[sq as usize], side).is_some_and(|p| self.royal & (1 << p) != 0)
                && self.is_attacked(pos, sq, side.flip())
        })
    }

    pub fn in_check(&self, pos: &Position) -> bool {
        self.royal_attacked(pos, pos.side)
    }

    #[allow(clippy::too_many_arguments)]
    fn push(
        &self,
        out: &mut Vec<Move>,
        side: Side,
        from: Sq,
        to: Sq,
        piece: u8,
        capture: bool,
        kind: MoveKind,
        passed: Option<Sq>,
    ) {
        let base = Move {
            from,
            to,
            piece,
            promotion: None,
            capture,
            kind,
            passed,
        };
        match &self.program.pieces[piece as usize].promotion {
            Some((rank, targets)) if self.rank[side.index()][to as usize] == *rank => {
                out.extend(targets.iter().map(|&t| Move {
                    promotion: Some(t as u8),
                    ..base
                }));
            }
            _ => out.push(base),
        }
    }

    /// Handles a move onto `to` by an instruction with `mode`. Returns whether the square
    /// was empty, so rides know to keep going.
    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    fn target(
        &self,
        pos: &Position,
        out: &mut Vec<Move>,
        from: Sq,
        to: Sq,
        piece: u8,
        mode: MoveMode,
        passed: Option<Sq>,
    ) -> bool {
        let us = pos.side;
        let c = pos.cells[to as usize];
        if c == EMPTY {
            if mode != MoveMode::Capture {
                self.push(out, us, from, to, piece, false, MoveKind::Normal, passed);
            } else if let Some(ep) = pos.ep
                && ep.square == to
                && ep.piece == piece
            {
                let kind = MoveKind::EnPassant {
                    captured: ep.captured,
                };
                self.push(out, us, from, to, piece, true, kind, None);
            }
            return true;
        }
        if c != OFF && own_piece(c, us.flip()).is_some() && mode != MoveMode::Quiet {
            self.push(out, us, from, to, piece, true, MoveKind::Normal, None);
        }
        false
    }

    /// Moves that follow the movement rules but may leave a royal piece attacked.
    pub fn pseudo_legal_moves(&self, pos: &Position, out: &mut Vec<Move>) {
        let us = pos.side;
        let code = &self.code[us.index()];
        let ranks = &self.rank[us.index()];
        for &from in &self.squares {
            let Some(piece) = own_piece(pos.cells[from as usize], us) else {
                continue;
            };
            let ops = &code[piece as usize];
            let mut i = 0;
            while i < ops.len() {
                match ops[i] {
                    Op::OnRank { rank } => {
                        if ranks[from as usize] != rank {
                            i += 1;
                        }
                    }
                    Op::Leap { off, mode } => {
                        let to = (from as i32 + off as i32) as Sq;
                        self.target(pos, out, from, to, piece, mode, None);
                    }
                    Op::Ride { off, max, mode } => {
                        let mut to = from as i32;
                        for _ in 0..max {
                            to += off as i32;
                            if !self.target(pos, out, from, to as Sq, piece, mode, None) {
                                break;
                            }
                        }
                    }
                    Op::Run {
                        off,
                        dist,
                        mode,
                        ep,
                    } => {
                        let off = off as i32;
                        let f = from as i32;
                        if (1..dist as i32).all(|k| pos.cells[(f + off * k) as usize] == EMPTY) {
                            let passed = ep.then(|| (f + off) as Sq);
                            let to = (f + off * dist as i32) as Sq;
                            self.target(pos, out, from, to, piece, mode, passed);
                        }
                    }
                }
                i += 1;
            }
        }
        self.castling_moves(pos, out);
    }

    fn castling_moves(&self, pos: &Position, out: &mut Vec<Move>) {
        let us = pos.side;
        let them = us.flip();
        for (i, c) in self.castles.iter().enumerate() {
            if pos.castling & (1 << (2 * i + us.index())) == 0 {
                continue;
            }
            let c = &c[us.index()];
            let Some(king) = own_piece(pos.cells[c.king_from as usize], us)
                .filter(|&p| self.royal & (1 << p) != 0)
            else {
                continue;
            };
            if own_piece(pos.cells[c.rook_from as usize], us).is_none()
                || c.empty.iter().any(|&s| pos.cells[s as usize] != EMPTY)
                || c.safe.iter().any(|&s| self.is_attacked(pos, s, them))
            {
                continue;
            }
            out.push(Move {
                from: c.king_from,
                to: c.king_to,
                piece: king,
                promotion: None,
                capture: false,
                kind: MoveKind::Castle { index: i as u8 },
                passed: None,
            });
        }
    }

    pub fn legal_moves(&self, pos: &Position) -> Vec<Move> {
        let mut moves = Vec::new();
        let mut scratch = pos.clone();
        self.legal_moves_into(pos, &mut moves, &mut scratch);
        moves
    }

    /// Fills `out` with the legal moves, using `scratch` to try each one; none once the
    /// game is over. With forced captures, only the captures are kept if there are any.
    fn legal_moves_into(&self, pos: &Position, out: &mut Vec<Move>, scratch: &mut Position) {
        out.clear();
        if self.game_over(pos) {
            return;
        }
        self.pseudo_legal_moves(pos, out);
        if self.royal != 0 {
            self.keep_royals_safe(pos, out, scratch);
        }
        if self.program.repeats {
            merge_repeats(out);
        }
        if self.program.forced_captures && out.iter().any(|m| m.capture) {
            out.retain(|m| m.capture);
        }
    }

    /// Drops the moves that leave a royal piece of the mover attacked.
    fn keep_royals_safe(&self, pos: &Position, out: &mut Vec<Move>, scratch: &mut Position) {
        let us = pos.side;
        let royals: Vec<Sq> = self
            .squares
            .iter()
            .copied()
            .filter(|&sq| {
                own_piece(pos.cells[sq as usize], us).is_some_and(|p| self.royal & (1 << p) != 0)
            })
            .collect();
        // When no royal piece is attacked now, an ordinary move by another piece can only
        // expose one along a line through the square it left: a leap's attack doesn't
        // depend on other squares, and the piece's new square can only block.
        let in_check = royals
            .iter()
            .any(|&sq| self.is_attacked(pos, sq, us.flip()));
        // Try each move on the board in place and put the touched squares back after,
        // instead of copying the whole position. Only a royal piece that itself moves
        // changes square.
        let theirs = if self.blast.is_empty() {
            0
        } else {
            self.royal_count(&pos.cells, us.flip())
        };
        scratch.cells.copy_from_slice(&pos.cells);
        out.retain(|m| {
            if self.explodes(m) {
                return self.blast_keeps_royals_safe(pos, m, scratch, royals.len(), theirs);
            }
            // A promotion can make a piece royal, or stop it being royal, so look at the
            // whole position after it.
            if m.promotion.is_some() {
                self.make_into(pos, m, scratch);
                let safe = !self.royal_attacked(scratch, us);
                scratch.cells.copy_from_slice(&pos.cells);
                return safe;
            }
            let only_opened_line =
                !in_check && m.kind == MoveKind::Normal && self.royal & (1 << m.piece) == 0;
            self.place(pos, m, &mut scratch.cells);
            let safe = royals.iter().all(|&sq| {
                let sq = if sq == m.from { m.to } else { sq };
                if only_opened_line {
                    !self.attacked_through(scratch, sq, us.flip(), m.from)
                } else {
                    !self.is_attacked(scratch, sq, us.flip())
                }
            });
            self.unplace(pos, m, &mut scratch.cells);
            safe
        });
    }

    /// Whether a capture with explosions leaves the mover's royal pieces safe: it may not
    /// blow up one of them, and one that blows up an enemy royal piece ends the game, so
    /// it's always allowed. `mine` and `theirs` count each side's royal pieces before.
    fn blast_keeps_royals_safe(
        &self,
        pos: &Position,
        m: &Move,
        scratch: &mut Position,
        mine: usize,
        theirs: usize,
    ) -> bool {
        let (us, them) = (pos.side, pos.side.flip());
        self.make_into(pos, m, scratch);
        let safe = if self.royal_count(&scratch.cells, us) < mine {
            false
        } else if self.royal_count(&scratch.cells, them) < theirs {
            true
        } else {
            !self.royal_attacked(scratch, us)
        };
        scratch.cells.copy_from_slice(&pos.cells);
        safe
    }

    fn royal_count(&self, cells: &[u8], side: Side) -> usize {
        self.squares
            .iter()
            .filter(|&&sq| {
                own_piece(cells[sq as usize], side).is_some_and(|p| self.royal & (1 << p) != 0)
            })
            .count()
    }

    /// Moves the pieces for `m` on `cells`, which start equal to `pos.cells`.
    fn place(&self, pos: &Position, m: &Move, cells: &mut [u8]) {
        let us = pos.side;
        cells[m.from as usize] = EMPTY;
        match m.kind {
            MoveKind::Normal => {}
            MoveKind::EnPassant { captured } => cells[captured as usize] = EMPTY,
            MoveKind::Castle { index } => {
                let c = &self.castles[index as usize][us.index()];
                cells[c.rook_from as usize] = EMPTY;
                cells[c.rook_to as usize] = pos.cells[c.rook_from as usize];
            }
        }
        cells[m.to as usize] = cell(us, m.promotion.unwrap_or(m.piece));
    }

    /// Undoes [`Vm::place`] by copying the touched squares back from `pos`.
    fn unplace(&self, pos: &Position, m: &Move, cells: &mut [u8]) {
        for sq in [m.from, m.to] {
            cells[sq as usize] = pos.cells[sq as usize];
        }
        match m.kind {
            MoveKind::Normal => {}
            MoveKind::EnPassant { captured } => {
                cells[captured as usize] = pos.cells[captured as usize];
            }
            MoveKind::Castle { index } => {
                let c = &self.castles[index as usize][pos.side.index()];
                for sq in [c.rook_from, c.rook_to] {
                    cells[sq as usize] = pos.cells[sq as usize];
                }
            }
        }
    }

    /// Writes the position after `m` into `next`, without allocating.
    pub fn make_into(&self, pos: &Position, m: &Move, next: &mut Position) {
        next.cells.copy_from_slice(&pos.cells);
        self.place(pos, m, &mut next.cells);
        next.ep = m.passed.map(|square| EnPassant {
            square,
            captured: m.to,
            piece: m.piece,
        });
        next.castling =
            pos.castling & self.rights_kept[m.from as usize] & self.rights_kept[m.to as usize];
        if self.explodes(m) {
            // The capturing piece and everything around it, except the spared kinds.
            for &sq in &self.blast[m.to as usize] {
                let c = next.cells[sq as usize];
                if c != EMPTY && self.spare & (1 << ((c & 0x3F) - 1)) == 0 {
                    next.cells[sq as usize] = EMPTY;
                    next.castling &= self.rights_kept[sq as usize];
                }
            }
            next.cells[m.to as usize] = EMPTY;
        }
        next.side = pos.side.flip();
    }

    pub fn make(&self, pos: &Position, m: &Move) -> Position {
        let mut next = pos.clone();
        self.make_into(pos, m, &mut next);
        next
    }

    /// Counts move sequences of length `depth`. Reuses one move list and two positions
    /// per level, so the search allocates nothing after it starts.
    pub fn perft(&self, pos: &Position, depth: u32) -> u64 {
        let levels = depth as usize + 1;
        let mut moves = vec![Vec::with_capacity(64); levels];
        let mut scratch = vec![pos.clone(); levels];
        let mut next = vec![pos.clone(); levels];
        self.perft_with(pos, depth, &mut moves, &mut scratch, &mut next)
    }

    fn perft_with(
        &self,
        pos: &Position,
        depth: u32,
        moves: &mut [Vec<Move>],
        scratch: &mut [Position],
        next: &mut [Position],
    ) -> u64 {
        if depth == 0 {
            return 1;
        }
        let (list, moves) = moves.split_first_mut().unwrap();
        let (tmp, scratch) = scratch.split_first_mut().unwrap();
        self.legal_moves_into(pos, list, tmp);
        if depth == 1 {
            return list.len() as u64;
        }
        let (child, next) = next.split_first_mut().unwrap();
        let mut total = 0;
        for m in list.iter() {
            self.make_into(pos, m, child);
            total += self.perft_with(child, depth - 1, moves, scratch, next);
        }
        total
    }
}
