//! A fuzzer for Tempo: it writes random rules files and checks two things.
//!
//! - **No crashes.** Any text, however broken, must give either a program or error
//!   messages, never a crash. Broken files come from mangling the examples and the
//!   random games: deleting, repeating, and swapping words, and putting in extreme numbers.
//! - **The modes agree.** A random game that passes the checker must produce exactly the
//!   same legal moves, check status, and positions in the simple mode and the faster mode
//!   in random games, and the same perft counts. (The generated Rust code is checked
//!   against the simple mode by the `tempo-native` tests, on random games compiled at
//!   build time.)
//!
//! Every random choice comes from a seed, so any failure can be replayed exactly.

use tempo::check::Side;
use tempo::{Program, Vm};

/// The random games that `tempo-native` compiles to Rust at build time: this many,
/// with seeds counting up from `COMPILED_FIRST_SEED`, on boards of at most 64 squares.
pub const COMPILED_GAMES: u64 = 64;
pub const COMPILED_FIRST_SEED: u64 = 1_000_000;

/// A small deterministic random number generator.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        // Mix the seed so nearby seeds give unrelated games; never let the state be zero.
        let mut z = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        Rng((z ^ (z >> 31)) | 1)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// A number in `0..n`.
    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n.max(1) as u64) as usize
    }

    /// A number in `lo..=hi`.
    pub fn range(&mut self, lo: usize, hi: usize) -> usize {
        lo + self.below(hi - lo + 1)
    }

    /// True with probability `percent` / 100.
    pub fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

const DIRECTIONS: &[&str] = &[
    "orthogonal",
    "diagonal",
    "all",
    "forward",
    "backward",
    "sideways",
    "forward-diagonal",
    "backward-diagonal",
];

fn square(file: usize, rank: usize) -> String {
    format!("{}{}", (b'a' + file as u8) as char, rank + 1)
}

/// Writes a random rules file that should pass the checker, with a board of at most
/// `max_squares` squares.
pub fn random_rules(seed: u64, max_squares: usize) -> String {
    let mut rng = Rng::new(seed);
    let (w, h) = loop {
        let (w, h) = (rng.range(3, 10), rng.range(3, 10));
        if w * h <= max_squares {
            break (w, h);
        }
    };
    let longest = w.max(h) - 1;
    let pieces = rng.range(2, 6);
    let mut symbols: Vec<char> = ('A'..='Z').collect();
    let symbols: Vec<char> = (0..pieces)
        .map(|_| symbols.remove(rng.below(symbols.len())))
        .collect();
    let royal = rng.chance(70).then(|| rng.below(pieces));

    let mut out = format!("game \"Random {seed}\"\nboard {w} by {h}\n\n");
    for (i, &symbol) in symbols.iter().enumerate() {
        out.push_str(&format!("piece p{i} {symbol} {{\n"));
        for _ in 0..rng.range(1, 3) {
            let line = match rng.below(3) {
                0 => {
                    let dirs = random_directions(&mut rng);
                    let distance = if rng.chance(30) {
                        format!(" {}", rng.range(1, 3.min(longest)))
                    } else {
                        String::new()
                    };
                    format!("step {dirs}{distance}")
                }
                1 => {
                    let dirs = random_directions(&mut rng);
                    let limit = if rng.chance(30) {
                        format!(" up to {}", rng.range(1, longest))
                    } else {
                        String::new()
                    };
                    format!("slide {dirs}{limit}")
                }
                _ => {
                    let (a, b) = loop {
                        let (a, b) = (rng.range(0, 3.min(longest)), rng.range(0, 3.min(longest)));
                        if a + b > 0 {
                            break (a, b);
                        }
                    };
                    format!("leap ({a}, {b})")
                }
            };
            out.push_str("  ");
            out.push_str(&line);
            match rng.below(5) {
                0 => out.push_str(" quiet"),
                1 => out.push_str(" capture"),
                _ => {}
            }
            if rng.chance(15) {
                out.push_str(&format!(" from rank {}", rng.range(1, h)));
            }
            out.push('\n');
        }
        if royal == Some(i) {
            out.push_str("  royal\n");
        }
        if rng.chance(25) {
            let to: Vec<String> = (0..rng.range(1, 3))
                .map(|_| format!("p{}", rng.below(pieces)))
                .collect();
            out.push_str(&format!(
                "  promote on rank {} to {}\n",
                rng.range(1, h),
                to.join(" ")
            ));
        }
        out.push_str("}\n\n");
    }

    // The setup: White in the bottom ranks, Black in the top ones, each with at most one
    // royal piece, placed on its first rank.
    let mut board: Vec<Option<(Side, usize)>> = vec![None; w * h];
    let rows = (h / 3).max(1);
    for side in [Side::White, Side::Black] {
        let rank = |r: usize| if side == Side::White { r } else { h - 1 - r };
        if let Some(k) = royal {
            board[rank(0) * w + rng.below(w)] = Some((side, k));
        }
        for r in 0..rows {
            for f in 0..w {
                let sq = rank(r) * w + f;
                if board[sq].is_none() && rng.chance(45) {
                    let p = loop {
                        let p = rng.below(pieces);
                        if Some(p) != royal {
                            break p;
                        }
                    };
                    board[sq] = Some((side, p));
                }
            }
        }
        // Every side needs at least one piece.
        if !board
            .iter()
            .any(|c| matches!(c, Some((s, _)) if *s == side))
        {
            board[rank(0) * w] = Some((side, (royal.unwrap_or(0) + 1) % pieces));
        }
    }
    let ranks: Vec<String> = (0..h)
        .rev()
        .map(|r| {
            let mut text = String::new();
            let mut empty = 0;
            for f in 0..w {
                match board[r * w + f] {
                    None => empty += 1,
                    Some((side, p)) => {
                        if empty > 0 {
                            text.push_str(&empty.to_string());
                            empty = 0;
                        }
                        let c = symbols[p];
                        text.push(if side == Side::White {
                            c
                        } else {
                            c.to_ascii_lowercase()
                        });
                    }
                }
            }
            if empty > 0 {
                text.push_str(&empty.to_string());
            }
            text
        })
        .collect();
    out.push_str(&format!("setup \"{}\"\n\n", ranks.join("/")));

    // Castling, when White's royal piece shares the first rank with another piece.
    if let Some(k) = royal {
        let king = (0..w).find(|&f| board[f] == Some((Side::White, k)));
        let rooks: Vec<usize> = (0..w)
            .filter(|&f| matches!(board[f], Some((Side::White, p)) if p != k))
            .collect();
        if let Some(kf) = king
            && !rooks.is_empty()
            && rng.chance(40)
        {
            let mut used = vec![kf];
            for (n, &rf) in rooks.iter().take(2).enumerate() {
                // The king must move, each castling move its own way, and the two pieces
                // must end on different squares.
                let Some(kt) = (0..w).map(|_| rng.below(w)).find(|f| !used.contains(f)) else {
                    break;
                };
                used.push(kt);
                let rt = loop {
                    let rt = rng.below(w);
                    if rt != kt {
                        break rt;
                    }
                };
                out.push_str(&format!(
                    "castle side{n} king {} {} rook {} {}\n",
                    square(kf, 0),
                    square(kt, 0),
                    square(rf, 0),
                    square(rt, 0)
                ));
            }
            out.push('\n');
        }
    }

    if rng.chance(30) {
        out.push_str("rule en-passant\n");
    }
    if rng.chance(20) {
        out.push_str("rule forced-captures\n");
    }
    if rng.chance(20) {
        let mut line = format!("rule explosions radius {}", rng.range(1, 2));
        if rng.chance(50) {
            line.push_str(&format!(" spare p{}", rng.below(pieces)));
        }
        out.push_str(&line);
        out.push('\n');
    }
    out.push('\n');

    match royal {
        Some(k) => {
            out.push_str("win by checkmate\n");
            if rng.chance(30) {
                out.push_str(&format!("win by capturing p{k}\n"));
            }
        }
        None => out.push_str("win by no-moves\n"),
    }
    if rng.chance(20) {
        let goal = square(rng.below(w), rng.range(h / 2, h - 1));
        out.push_str(&format!(
            "win by reaching {goal} with p{}\n",
            rng.below(pieces)
        ));
    }
    if rng.chance(50) {
        out.push_str("draw by stalemate\n");
    }
    out
}

fn random_directions(rng: &mut Rng) -> String {
    let n = rng.range(1, 2);
    let dirs: Vec<&str> = (0..n).map(|_| *rng.pick(DIRECTIONS)).collect();
    dirs.join(" ")
}

/// Words and numbers worth trying in broken files: keywords in the wrong place, and
/// numbers at and past every limit.
const NOISE: &[&str] = &[
    "game",
    "board",
    "by",
    "piece",
    "setup",
    "castle",
    "king",
    "rook",
    "rule",
    "win",
    "draw",
    "step",
    "slide",
    "leap",
    "royal",
    "promote",
    "on",
    "rank",
    "to",
    "up",
    "quiet",
    "capture",
    "from",
    "radius",
    "spare",
    "with",
    "explosions",
    "en-passant",
    "forced-captures",
    "checkmate",
    "no-moves",
    "capturing",
    "reaching",
    "stalemate",
    "repetition",
    "fifty-moves",
    "all",
    "forward",
    "(",
    ")",
    ",",
    "{",
    "}",
    "\"",
    "\"\"",
    "\"8/8\"",
    "a1",
    "z99",
    "p0",
    "Q",
    "0",
    "1",
    "16",
    "17",
    "255",
    "256",
    "65535",
    "4294967296",
    "99999999999999999999",
    "-1",
    "#",
    "\n",
    "é",
    "\0",
];

/// Mangles a rules file: a few random deletions, repeats, swaps, and insertions of words.
pub fn mutate(source: &str, rng: &mut Rng) -> String {
    let mut words: Vec<String> = source
        .split_inclusive(|c: char| c.is_whitespace())
        .map(String::from)
        .collect();
    for _ in 0..rng.range(1, 4) {
        if words.is_empty() {
            words.push(rng.pick(NOISE).to_string());
            continue;
        }
        let i = rng.below(words.len());
        match rng.below(6) {
            0 => {
                words.remove(i);
            }
            1 => {
                let w = words[i].clone();
                words.insert(i, w);
            }
            2 => {
                let j = rng.below(words.len());
                words.swap(i, j);
            }
            3 => words.insert(i, format!("{} ", rng.pick(NOISE))),
            4 => words[i] = format!("{} ", rng.pick(NOISE)),
            _ => {
                // Cut the file short, possibly in the middle of a word.
                let text: String = words.concat();
                let mut cut = rng.below(text.len() + 1);
                while !text.is_char_boundary(cut) {
                    cut -= 1;
                }
                return text[..cut].to_string();
            }
        }
    }
    words.concat()
}

/// Runs everything Tempo does with a rules file. Returns the program if it passed the
/// checker. A crash anywhere in here is a bug.
pub fn exercise(source: &str) -> Option<Program> {
    let program = match tempo::load(source) {
        Ok(p) => p,
        Err(errors) => {
            assert!(!errors.is_empty(), "rejected without any error message");
            for e in &errors {
                let _ = e.render(source, "fuzz.tempo");
            }
            return None;
        }
    };
    let start = program.start_position();
    let _ = program.legal_moves(&start);
    if let Ok(vm) = Vm::new(&program) {
        let _ = vm.legal_moves(&vm.start_position());
    }
    let _ = tempo::codegen::generate(&program);
    Some(program)
}

/// What a comparison covered.
#[derive(Debug, Default, Clone, Copy)]
pub struct Coverage {
    pub positions: usize,
    pub sequences: u64,
}

/// Checks that the simple mode and the faster mode agree on `program`: the same legal
/// moves, check status, and positions through `games` random games, and the same perft
/// counts from the start.
pub fn compare_modes(program: &Program, seed: u64, games: usize) -> Result<Coverage, String> {
    let vm = Vm::new(program)?;
    let mut rng = Rng::new(seed ^ 0x5151);
    let mut coverage = Coverage::default();
    let start = program.start_position();
    for depth in 1..=3 {
        let expected = program.perft(&start, depth);
        let got = vm.perft(&vm.start_position(), depth);
        if got != expected {
            let place = find_difference(program, &vm, &start, &vm.start_position(), depth)
                .unwrap_or_default();
            return Err(format!(
                "perft {depth} from the start: simple mode {expected}, faster mode {got}\n  after:{place}"
            ));
        }
        coverage.sequences += got;
        if expected > 20_000 {
            break;
        }
    }
    for game in 0..games {
        let mut pos = start;
        let mut fast = vm.start_position();
        let mut played: Vec<String> = Vec::new();
        for _ in 0..80 {
            let at = || format!("game {game}, after: {}", played.join(" "));
            if fast != vm.position(&pos) {
                return Err(format!("{}: the positions differ", at()));
            }
            let moves = program.legal_moves(&pos);
            let fast_moves = vm.legal_moves(&fast);
            let mut expected: Vec<String> = moves.iter().map(|m| program.move_name(m)).collect();
            let mut got: Vec<String> = fast_moves.iter().map(|m| vm.move_name(m)).collect();
            expected.sort();
            got.sort();
            if let Some(w) = expected.windows(2).find(|w| w[0] == w[1]) {
                return Err(format!("{}: the move {} is listed twice", at(), w[0]));
            }
            if got != expected {
                let only = |a: &[String], b: &[String]| -> Vec<String> {
                    a.iter().filter(|m| !b.contains(m)).cloned().collect()
                };
                return Err(format!(
                    "{}\n  only the simple mode: {:?}\n  only the faster mode: {:?}",
                    at(),
                    only(&expected, &got),
                    only(&got, &expected)
                ));
            }
            if program.in_check(&pos) != vm.in_check(&fast) {
                return Err(format!("{}: check status differs", at()));
            }
            coverage.positions += 1;
            if moves.is_empty() {
                break;
            }
            let i = rng.below(moves.len());
            let name = program.move_name(&moves[i]);
            let m = fast_moves
                .iter()
                .find(|m| vm.move_name(m) == name)
                .expect("same names");
            played.push(name);
            pos = program.make(&pos, &moves[i]);
            fast = vm.make(&fast, m);
        }
    }
    Ok(coverage)
}

/// Follows the moves whose perft counts differ down to the first position where the two
/// modes list different moves, and describes it.
fn find_difference(
    program: &Program,
    vm: &Vm,
    pos: &tempo::interp::Position,
    fast: &tempo::vm::Position,
    depth: u32,
) -> Option<String> {
    let moves = program.legal_moves(pos);
    let fast_moves = vm.legal_moves(fast);
    let mut expected: Vec<String> = moves.iter().map(|m| program.move_name(m)).collect();
    let mut got: Vec<String> = fast_moves.iter().map(|m| vm.move_name(m)).collect();
    expected.sort();
    got.sort();
    if expected != got {
        return Some(format!(
            "\n  simple mode: {expected:?}\n  faster mode: {got:?}\n  check: {} / {}",
            program.in_check(pos),
            vm.in_check(fast)
        ));
    }
    if fast != &vm.position(pos) {
        return Some("\n  the positions differ".to_string());
    }
    if depth <= 1 {
        return None;
    }
    for m in &moves {
        let name = program.move_name(m);
        let f = fast_moves.iter().find(|f| vm.move_name(f) == name)?;
        let (next, fast_next) = (program.make(pos, m), vm.make(fast, f));
        if program.perft(&next, depth - 1) != vm.perft(&fast_next, depth - 1) {
            let rest = find_difference(program, vm, &next, &fast_next, depth - 1)?;
            return Some(format!(" {name}{rest}"));
        }
    }
    None
}
