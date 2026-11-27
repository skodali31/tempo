//! Meaning-level checks: things that parse fine but make no sense, like a piece with no
//! moves, a promotion to a piece that doesn't exist, or a setup that doesn't fit the
//! board. All problems are reported together, sorted by position.
//!
//! The output, `Rules`, is the checked game with names resolved to indexes. Later stages
//! work from it and can assume it is consistent.

use std::collections::HashMap;

use crate::ast::*;
use crate::diagnostic::{Diagnostic, Span};

/// The largest board side Tempo accepts.
pub const MAX_BOARD: u32 = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    White,
    Black,
}

impl Side {
    pub const fn flip(self) -> Side {
        match self {
            Side::White => Side::Black,
            Side::Black => Side::White,
        }
    }

    pub const fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rules {
    pub name: String,
    pub width: u8,
    pub height: u8,
    pub pieces: Vec<PieceRules>,
    /// Starting position, indexed by `rank * width + file`; values index `pieces`.
    pub setup: Vec<Option<(Side, usize)>>,
    pub castles: Vec<CastleRule>,
    pub en_passant: bool,
    pub forced_captures: bool,
    pub explosions: Option<Explosions>,
    pub wins: Vec<WinRule>,
    pub draws: Vec<DrawDef>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PieceRules {
    pub name: String,
    pub symbol: char,
    pub moves: Vec<MoveRule>,
    pub royal: bool,
    pub promotion: Option<Promotion>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveMode {
    /// Moves to empty squares and captures.
    Both,
    /// Only to empty squares.
    Quiet,
    /// Only captures.
    Capture,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MoveShape {
    Step {
        dirs: Vec<Direction>,
        distance: u8,
    },
    Slide {
        dirs: Vec<Direction>,
        limit: Option<u8>,
    },
    Leap {
        dx: u8,
        dy: u8,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MoveRule {
    pub shape: MoveShape,
    pub mode: MoveMode,
    /// 0-based rank counted from the mover's side.
    pub from_rank: Option<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Promotion {
    /// 0-based rank counted from the mover's side.
    pub rank: u8,
    pub to: Vec<usize>,
}

/// Squares are written from White's side; Black's castling is the mirror image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CastleRule {
    pub name: String,
    pub king_from: Square,
    pub king_to: Square,
    pub rook_from: Square,
    pub rook_to: Square,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Explosions {
    pub radius: u8,
    pub spare: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WinRule {
    Checkmate,
    NoMoves,
    Capturing(usize),
    /// Squares are written from White's side and mirrored for Black.
    Reaching {
        squares: Vec<Square>,
        piece: usize,
    },
}

pub fn check(file: &File) -> Result<Rules, Vec<Diagnostic>> {
    let mut c = Checker { errors: Vec::new() };
    let rules = c.file(file);
    if c.errors.is_empty() {
        Ok(rules.expect("no errors means the rules were built"))
    } else {
        // Errors at a specific place first, in file order; "missing line" errors last.
        c.errors
            .sort_by_key(|d| (d.span == Span::FILE_START, d.span.line, d.span.col));
        Err(c.errors)
    }
}

struct Checker {
    errors: Vec<Diagnostic>,
}

/// A singleton line (`game`, `board`, `setup`): its value and where it was written.
type Once<T> = Option<(T, Span)>;

fn square_name((file, rank): Square) -> String {
    format!("{}{}", (b'a' + file) as char, rank + 1)
}

impl Checker {
    fn error(&mut self, d: Diagnostic) {
        self.errors.push(d);
    }

    fn once<T>(&mut self, slot: &mut Once<T>, value: T, span: Span, what: &str) {
        match slot {
            Some((_, first)) => {
                let line = first.line;
                self.error(
                    Diagnostic::new(format!("'{what}' appears more than once"), span)
                        .with_help(format!("the first '{what}' is on line {line}")),
                );
            }
            None => *slot = Some((value, span)),
        }
    }

    fn missing(&mut self, what: &str, example: &str) {
        self.error(
            Diagnostic::new(format!("this file has no '{what}' line"), Span::FILE_START)
                .with_help(format!("add one, like '{example}'")),
        );
    }

    fn file(&mut self, file: &File) -> Option<Rules> {
        let (mut game, mut board, mut setup) = (None, None, None);
        let mut pieces = Vec::new();
        let mut castles = Vec::new();
        let mut rules = Vec::new();
        let mut wins = Vec::new();
        let mut draws = Vec::new();
        for item in &file.items {
            match &item.kind {
                ItemKind::Game(name) => self.once(&mut game, name, item.span, "game"),
                ItemKind::Board { width, height } => {
                    self.once(&mut board, (width, height), item.span, "board");
                }
                ItemKind::Setup(s) => self.once(&mut setup, s, item.span, "setup"),
                ItemKind::Piece(p) => pieces.push(p),
                ItemKind::Castle(c) => castles.push(c),
                ItemKind::Rule(r) => rules.push((r, item.span)),
                ItemKind::Win(w) => wins.push((w, item.span)),
                ItemKind::Draw(d) => draws.push(d.clone()),
            }
        }
        if game.is_none() {
            self.missing("game", "game \"My variant\"");
        }
        if setup.is_none() {
            self.missing(
                "setup",
                "setup \"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR\"",
            );
        }
        if wins.is_empty() {
            self.missing("win", "win by checkmate");
        }
        if pieces.is_empty() {
            self.missing("piece", "piece knight N { leap (1, 2) }");
        }
        let Some(((width, height), _)) = board else {
            self.missing("board", "board 8 by 8");
            return None;
        };
        let (width, height) = (
            self.board_side(width, "wide")?,
            self.board_side(height, "tall")?,
        );

        let (piece_rules, names) = self.pieces(&pieces, width, height);
        let symbols: HashMap<char, usize> = piece_rules
            .iter()
            .enumerate()
            .map(|(i, p)| (p.symbol, i))
            .collect();
        let setup = setup.and_then(|(s, _)| self.setup(s, width, height, &symbols));

        let mut out = Rules {
            name: game.map(|(g, _)| g.node.clone()).unwrap_or_default(),
            width,
            height,
            pieces: piece_rules,
            setup: setup.unwrap_or_default(),
            castles: Vec::new(),
            en_passant: false,
            forced_captures: false,
            explosions: None,
            wins: Vec::new(),
            draws,
        };
        for (rule, span) in rules {
            self.rule(rule, span, &names, &mut out);
        }
        for (win, _) in wins {
            if let Some(w) = self.win(win, &names, width, height) {
                out.wins.push(w);
            }
        }
        if !out.setup.is_empty() {
            self.royals(&out, &wins_span(file));
            for c in castles {
                if let Some(rule) = self.castle(c, &out) {
                    out.castles.push(rule);
                }
            }
        }
        Some(out)
    }

    fn board_side(&mut self, n: &Spanned<u32>, word: &str) -> Option<u8> {
        if (1..=MAX_BOARD).contains(&n.node) {
            Some(n.node as u8)
        } else {
            self.error(
                Diagnostic::new(
                    format!("the board can be 1 to {MAX_BOARD} squares {word}"),
                    n.span,
                )
                .with_label(format!("{} is out of range", n.node)),
            );
            None
        }
    }

    fn rank(&mut self, r: &Spanned<u32>, height: u8) -> Option<u8> {
        if (1..=height as u32).contains(&r.node) {
            Some(r.node as u8 - 1)
        } else {
            self.error(
                Diagnostic::new(format!("there's no rank {} on this board", r.node), r.span)
                    .with_help(format!("ranks go from 1 to {height}")),
            );
            None
        }
    }

    /// Looks up a piece by name, reporting a helpful error if it doesn't exist.
    fn piece_index(
        &mut self,
        name: &Spanned<String>,
        names: &HashMap<String, usize>,
    ) -> Option<usize> {
        if let Some(&i) = names.get(&name.node) {
            return Some(i);
        }
        let known: Vec<&str> = names.keys().map(String::as_str).collect();
        let mut sorted = known.clone();
        sorted.sort_unstable();
        let err = Diagnostic::new(
            format!("there's no piece called '{}'", name.node),
            name.span,
        );
        self.error(match crate::diagnostic::did_you_mean(&name.node, &known) {
            Some(s) => err.with_help(format!("did you mean '{s}'?")),
            None => err.with_help(format!("the pieces are: {}", sorted.join(", "))),
        });
        None
    }

    fn pieces(
        &mut self,
        defs: &[&PieceDef],
        width: u8,
        height: u8,
    ) -> (Vec<PieceRules>, HashMap<String, usize>) {
        let mut names: HashMap<String, usize> = HashMap::new();
        let mut first_line: HashMap<String, u32> = HashMap::new();
        let mut symbols: HashMap<char, u32> = HashMap::new();
        let mut out = Vec::new();

        for def in defs {
            if let Some(line) = first_line.get(&def.name.node) {
                self.error(
                    Diagnostic::new(
                        format!("there's already a piece called '{}'", def.name.node),
                        def.name.span,
                    )
                    .with_help(format!("the first one is on line {line}")),
                );
            } else {
                first_line.insert(def.name.node.clone(), def.name.span.line);
                names.insert(def.name.node.clone(), out.len());
            }

            let mut chars = def.symbol.node.chars();
            let symbol = match (chars.next(), chars.next()) {
                (Some(c), None) if c.is_ascii_uppercase() => c,
                _ => {
                    self.error(
                        Diagnostic::new(
                            "a piece's symbol must be one capital letter",
                            def.symbol.span,
                        )
                        .with_help(format!(
                            "write it like 'piece {} {}'",
                            def.name.node,
                            def.symbol
                                .node
                                .chars()
                                .next()
                                .unwrap_or('X')
                                .to_ascii_uppercase()
                        )),
                    );
                    '?'
                }
            };
            if symbol != '?' {
                if let Some(line) = symbols.get(&symbol) {
                    self.error(
                        Diagnostic::new(
                            format!("another piece already uses the symbol '{symbol}'"),
                            def.symbol.span,
                        )
                        .with_help(format!(
                            "it's on line {line}; each piece needs its own letter"
                        )),
                    );
                } else {
                    symbols.insert(symbol, def.symbol.span.line);
                }
            }

            let mut piece = PieceRules {
                name: def.name.node.clone(),
                symbol,
                moves: Vec::new(),
                royal: false,
                promotion: None,
            };
            for stmt in &def.body {
                match &stmt.node {
                    PieceStmt::Move(m) => {
                        if let Some(rule) = self.move_rule(m, width, height) {
                            piece.moves.push(rule);
                        }
                    }
                    PieceStmt::Royal => piece.royal = true,
                    PieceStmt::Promote { .. } => {}
                }
            }
            if !def
                .body
                .iter()
                .any(|s| matches!(s.node, PieceStmt::Move(_)))
            {
                self.error(
                    Diagnostic::new(
                        format!("piece '{}' has no moves", def.name.node),
                        def.name.span,
                    )
                    .with_help("add a move such as 'step all' or 'leap (1, 2)'"),
                );
            }
            out.push(piece);
        }

        // Promotions refer to other pieces, so resolve them once every name is known.
        for (def, piece_index) in defs.iter().zip(0..) {
            let mut seen = false;
            for stmt in &def.body {
                let PieceStmt::Promote { rank, to } = &stmt.node else {
                    continue;
                };
                if seen {
                    self.error(
                        Diagnostic::new("a piece can only have one 'promote' line", stmt.span)
                            .with_help("list every choice on one line, like 'promote on rank 8 to queen rook'"),
                    );
                    continue;
                }
                seen = true;
                let rank = self.rank(rank, height);
                let to: Vec<usize> = to
                    .iter()
                    .filter_map(|n| self.piece_index(n, &names))
                    .collect();
                if let (Some(rank), Some(p)) = (rank, out.get_mut(piece_index)) {
                    p.promotion = Some(Promotion { rank, to });
                }
            }
        }
        (out, names)
    }

    fn distance(&mut self, n: &Spanned<u32>, max: u8, what: &str) -> Option<u8> {
        if n.node == 0 {
            self.error(Diagnostic::new(
                format!("{what} must be at least 1"),
                n.span,
            ));
            None
        } else if n.node >= max as u32 {
            self.error(
                Diagnostic::new(
                    format!("{what} of {} doesn't fit on this board", n.node),
                    n.span,
                )
                .with_help(format!("the board is {max} squares across at most")),
            );
            None
        } else {
            Some(n.node as u8)
        }
    }

    fn move_rule(&mut self, m: &MoveDef, width: u8, height: u8) -> Option<MoveRule> {
        let max = width.max(height);
        let mode = match (m.quiet, m.capture) {
            (Some(_), Some(span)) => {
                self.error(
                    Diagnostic::new("a move can't be both 'quiet' and 'capture'", span).with_help(
                        "leave both off to let the move go to empty squares and capture",
                    ),
                );
                return None;
            }
            (Some(_), None) => MoveMode::Quiet,
            (None, Some(_)) => MoveMode::Capture,
            (None, None) => MoveMode::Both,
        };
        let from_rank = match &m.from_rank {
            Some(r) => Some(self.rank(r, height)?),
            None => None,
        };
        let dir_list = |dirs: &[Spanned<Direction>]| {
            let mut out: Vec<Direction> = Vec::new();
            for d in dirs {
                if !out.contains(&d.node) {
                    out.push(d.node);
                }
            }
            out
        };
        let shape = match &m.shape {
            Shape::Step { dirs, distance } => MoveShape::Step {
                dirs: dir_list(dirs),
                distance: match distance {
                    Some(d) => self.distance(d, max, "a step distance")?,
                    None => 1,
                },
            },
            Shape::Slide { dirs, limit } => MoveShape::Slide {
                dirs: dir_list(dirs),
                limit: match limit {
                    Some(l) => Some(self.distance(l, max, "a slide limit")?),
                    None => None,
                },
            },
            Shape::Leap { dx, dy } => {
                if dx.node == 0 && dy.node == 0 {
                    self.error(
                        Diagnostic::new(
                            "a leap must move at least one square",
                            dx.span.to(dy.span),
                        )
                        .with_help("a knight is 'leap (1, 2)'"),
                    );
                    return None;
                }
                for n in [dx, dy] {
                    if n.node >= max as u32 {
                        self.error(Diagnostic::new(
                            format!("a leap of {} squares doesn't fit on this board", n.node),
                            n.span,
                        ));
                        return None;
                    }
                }
                MoveShape::Leap {
                    dx: dx.node as u8,
                    dy: dy.node as u8,
                }
            }
        };
        Some(MoveRule {
            shape,
            mode,
            from_rank,
        })
    }

    /// Parses the setup string, which works like the first field of a chess FEN: ranks
    /// from the top (Black's side) separated by '/', capital letters for White, small
    /// letters for Black, and numbers for runs of empty squares.
    fn setup(
        &mut self,
        s: &Spanned<String>,
        width: u8,
        height: u8,
        symbols: &HashMap<char, usize>,
    ) -> Option<Vec<Option<(Side, usize)>>> {
        let (w, h) = (width as usize, height as usize);
        // A span inside the string; +1 skips the opening quote. Setup strings are ASCII.
        let sub = |offset: usize, len: usize| Span {
            start: s.span.start + 1 + offset,
            end: s.span.start + 1 + offset + len,
            line: s.span.line,
            col: s.span.col + 1 + offset as u32,
        };
        let ranks: Vec<&str> = s.node.split('/').collect();
        if ranks.len() != h {
            self.error(
                Diagnostic::new(
                    format!("the setup has {} ranks, but the board has {h}", ranks.len()),
                    s.span,
                )
                .with_help("separate ranks with '/', starting from the top (Black's side)"),
            );
            return None;
        }

        let mut board = vec![None; w * h];
        let mut ok = true;
        let mut offset = 0;
        for (i, rank_text) in ranks.iter().enumerate() {
            let rank = h - 1 - i;
            let mut file = 0;
            let bytes = rank_text.as_bytes();
            let mut j = 0;
            while j < bytes.len() {
                let c = bytes[j] as char;
                if c.is_ascii_digit() {
                    let start = j;
                    while j < bytes.len() && bytes[j].is_ascii_digit() {
                        j += 1;
                    }
                    file += rank_text[start..j].parse::<usize>().unwrap_or(0);
                    continue;
                }
                match symbols.get(&c.to_ascii_uppercase()) {
                    Some(&piece) if c.is_ascii_alphabetic() => {
                        let side = if c.is_ascii_uppercase() {
                            Side::White
                        } else {
                            Side::Black
                        };
                        if file < w {
                            board[rank * w + file] = Some((side, piece));
                        }
                        file += 1;
                    }
                    _ => {
                        let mut letters: Vec<char> = symbols.keys().copied().collect();
                        letters.sort_unstable();
                        let letters: Vec<String> = letters.iter().map(char::to_string).collect();
                        self.error(
                            Diagnostic::new(
                                format!("'{c}' in the setup isn't the symbol of any piece"),
                                sub(offset + j, 1),
                            )
                            .with_help(format!(
                                "the symbols are {} (capitals for White, small letters for Black)",
                                letters.join(", ")
                            )),
                        );
                        ok = false;
                    }
                }
                j += 1;
            }
            if file != w && ok {
                self.error(
                    Diagnostic::new(
                        format!(
                            "this rank of the setup is {file} squares wide, but the board is {w}"
                        ),
                        sub(offset, rank_text.len().max(1)),
                    )
                    .with_label(format!("rank {}", rank + 1)),
                );
                ok = false;
            }
            offset += rank_text.len() + 1;
        }
        if !ok {
            return None;
        }
        for (side, word) in [(Side::White, "White"), (Side::Black, "Black")] {
            if !board
                .iter()
                .any(|sq| matches!(sq, Some((s, _)) if *s == side))
            {
                self.error(Diagnostic::new(
                    format!("{word} has no pieces in the setup"),
                    s.span,
                ));
                return None;
            }
        }
        Some(board)
    }

    /// Checkmate only makes sense if each side has exactly one royal piece to attack.
    fn royals(&mut self, rules: &Rules, win_spans: &[(WinDef, Span)]) {
        let Some(span) = win_spans
            .iter()
            .find(|(w, _)| *w == WinDef::Checkmate)
            .map(|(_, s)| *s)
        else {
            return;
        };
        if !rules.pieces.iter().any(|p| p.royal) {
            self.error(
                Diagnostic::new("'win by checkmate' needs a royal piece", span)
                    .with_help("mark the piece that can be checkmated with 'royal', like the king"),
            );
            return;
        }
        for (side, word) in [(Side::White, "White"), (Side::Black, "Black")] {
            let count = rules
                .setup
                .iter()
                .filter(|sq| matches!(sq, Some((s, p)) if *s == side && rules.pieces[*p].royal))
                .count();
            if count != 1 {
                self.error(
                    Diagnostic::new(
                        format!("checkmate needs exactly one royal piece per side, but {word} starts with {count}"),
                        span,
                    )
                    .with_help("check the setup line"),
                );
            }
        }
    }

    fn on_board(&mut self, sq: &Spanned<Square>, width: u8, height: u8) -> Option<Square> {
        let (f, r) = sq.node;
        if f < width && r < height {
            Some(sq.node)
        } else {
            self.error(Diagnostic::new(
                format!(
                    "{} is off the {width} by {height} board",
                    square_name(sq.node)
                ),
                sq.span,
            ));
            None
        }
    }

    fn castle(&mut self, c: &CastleDef, rules: &Rules) -> Option<CastleRule> {
        let (w, h) = (rules.width, rules.height);
        let squares =
            [&c.king_from, &c.king_to, &c.rook_from, &c.rook_to].map(|sq| self.on_board(sq, w, h));
        let [
            Some(king_from),
            Some(king_to),
            Some(rook_from),
            Some(rook_to),
        ] = squares
        else {
            return None;
        };
        if rules
            .castles
            .iter()
            .any(|existing| existing.name == c.name.node)
        {
            self.error(Diagnostic::new(
                format!("there's already a castling move called '{}'", c.name.node),
                c.name.span,
            ));
            return None;
        }
        if [king_to, rook_from, rook_to]
            .iter()
            .any(|sq| sq.1 != king_from.1)
        {
            self.error(
                Diagnostic::new(
                    "castling squares must all be on the same rank",
                    c.king_from.span.to(c.rook_to.span),
                )
                .with_help("the king and the other piece both move along one rank"),
            );
            return None;
        }
        if king_to == king_from {
            self.error(Diagnostic::new(
                "castling must move the king",
                c.king_to.span,
            ));
            return None;
        }
        if rook_to == king_to {
            self.error(Diagnostic::new(
                format!(
                    "the king and the other piece can't both end on {}",
                    square_name(king_to)
                ),
                c.rook_to.span,
            ));
            return None;
        }
        if let Some(other) = rules
            .castles
            .iter()
            .find(|e| e.king_from == king_from && e.king_to == king_to)
        {
            self.error(
                Diagnostic::new(
                    format!(
                        "castling '{}' already moves the king from {} to {}",
                        other.name,
                        square_name(king_from),
                        square_name(king_to)
                    ),
                    c.king_to.span,
                )
                .with_help("each castling move needs its own king destination"),
            );
            return None;
        }
        let at = |sq: Square| rules.setup[sq.1 as usize * w as usize + sq.0 as usize];
        let describe = |sq: Square| match at(sq) {
            None => "empty".to_string(),
            Some((side, p)) => format!("{:?}'s {}", side, rules.pieces[p].name),
        };
        if !matches!(at(king_from), Some((Side::White, p)) if rules.pieces[p].royal) {
            self.error(
                Diagnostic::new(
                    format!(
                        "castling needs White's royal piece on {} at the start, but it's {}",
                        square_name(king_from),
                        describe(king_from)
                    ),
                    c.king_from.span,
                )
                .with_help("castling squares are written from White's side"),
            );
            return None;
        }
        if !matches!(at(rook_from), Some((Side::White, p)) if !rules.pieces[p].royal) {
            self.error(Diagnostic::new(
                format!(
                    "castling needs a White piece on {} to move with the king, but it's {}",
                    square_name(rook_from),
                    describe(rook_from)
                ),
                c.rook_from.span,
            ));
            return None;
        }
        Some(CastleRule {
            name: c.name.node.clone(),
            king_from,
            king_to,
            rook_from,
            rook_to,
        })
    }

    fn rule(
        &mut self,
        rule: &RuleDef,
        span: Span,
        names: &HashMap<String, usize>,
        out: &mut Rules,
    ) {
        let duplicate = match rule {
            RuleDef::EnPassant => std::mem::replace(&mut out.en_passant, true),
            RuleDef::ForcedCaptures => std::mem::replace(&mut out.forced_captures, true),
            RuleDef::Explosions { radius, spare } => {
                let duplicate = out.explosions.is_some();
                let radius = match radius {
                    Some(r) if r.node == 0 || r.node >= out.width.max(out.height) as u32 => {
                        self.error(
                            Diagnostic::new("the explosion radius doesn't fit this board", r.span)
                                .with_help("atomic chess uses 'radius 1'"),
                        );
                        1
                    }
                    Some(r) => r.node as u8,
                    None => 1,
                };
                let spare = spare
                    .iter()
                    .filter_map(|n| self.piece_index(n, names))
                    .collect();
                out.explosions = Some(Explosions { radius, spare });
                duplicate
            }
        };
        if duplicate {
            self.error(Diagnostic::new("this rule is already turned on", span));
        }
    }

    fn win(
        &mut self,
        win: &WinDef,
        names: &HashMap<String, usize>,
        width: u8,
        height: u8,
    ) -> Option<WinRule> {
        Some(match win {
            WinDef::Checkmate => WinRule::Checkmate,
            WinDef::NoMoves => WinRule::NoMoves,
            WinDef::Capturing(name) => WinRule::Capturing(self.piece_index(name, names)?),
            WinDef::Reaching { squares, piece } => {
                let piece = self.piece_index(piece, names);
                let squares: Vec<Option<Square>> = squares
                    .iter()
                    .map(|sq| self.on_board(sq, width, height))
                    .collect();
                WinRule::Reaching {
                    squares: squares.into_iter().collect::<Option<_>>()?,
                    piece: piece?,
                }
            }
        })
    }
}

/// Each `win` line with its position, for errors about win conditions.
fn wins_span(file: &File) -> Vec<(WinDef, Span)> {
    file.items
        .iter()
        .filter_map(|item| match &item.kind {
            ItemKind::Win(w) => Some((w.clone(), item.span)),
            _ => None,
        })
        .collect()
}
