//! Checks Tempo's example games against [Fairy-Stockfish], an independent engine that
//! knows the same variants.
//!
//! Fairy-Stockfish is only run as a separate program, talked to over its standard input
//! and output with the UCI protocol. None of its code is part of Tempo. It's licensed
//! under the GPL, and this keeps the two apart.
//!
//! Tempo plays random games, and in every position both sides must list exactly the same
//! legal moves. Every few moves, the number of move sequences a few moves deep must match
//! too, which also checks the positions those moves lead to.
//!
//! [Fairy-Stockfish]: https://github.com/fairy-stockfish/Fairy-Stockfish

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use tempo::{Program, Vm};

/// The engine's program name, looked up on the `PATH`.
pub const ENGINE: &str = "fairy-stockfish";

/// The example games, with the name Fairy-Stockfish knows each one by.
pub const GAMES: &[(&str, &str)] = &[
    ("chess.tempo", "chess"),
    ("king_of_the_hill.tempo", "kingofthehill"),
    ("antichess.tempo", "antichess"),
    ("atomic.tempo", "atomic"),
];

/// A running Fairy-Stockfish.
pub struct Engine {
    child: Child,
    input: ChildStdin,
    output: BufReader<ChildStdout>,
}

impl Engine {
    /// Starts the engine and switches it to `variant`.
    pub fn start(variant: &str) -> Result<Engine, String> {
        let mut child = Command::new(ENGINE)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("couldn't start {ENGINE}: {e}"))?;
        let input = child.stdin.take().ok_or("no engine input")?;
        let output = BufReader::new(child.stdout.take().ok_or("no engine output")?);
        let mut engine = Engine {
            child,
            input,
            output,
        };
        engine.send("uci")?;
        engine.read_until(|line| line == "uciok")?;
        engine.send(&format!("setoption name UCI_Variant value {variant}"))?;
        engine.send("isready")?;
        engine.read_until(|line| line == "readyok")?;
        Ok(engine)
    }

    fn send(&mut self, command: &str) -> Result<(), String> {
        writeln!(self.input, "{command}")
            .and_then(|_| self.input.flush())
            .map_err(|e| format!("couldn't write to {ENGINE}: {e}"))
    }

    /// Reads lines up to and including the first that `done` accepts.
    fn read_until(&mut self, done: impl Fn(&str) -> bool) -> Result<Vec<String>, String> {
        let mut lines = Vec::new();
        loop {
            let mut line = String::new();
            let n = self
                .output
                .read_line(&mut line)
                .map_err(|e| format!("couldn't read from {ENGINE}: {e}"))?;
            if n == 0 {
                return Err(format!("{ENGINE} stopped unexpectedly"));
            }
            let line = line.trim().to_string();
            let finished = done(&line);
            lines.push(line);
            if finished {
                return Ok(lines);
            }
        }
    }

    /// Runs perft to `depth` after `moves` from the start, returning each first move with
    /// its count.
    pub fn divide(&mut self, moves: &[String], depth: u32) -> Result<Vec<(String, u64)>, String> {
        let mut position = String::from("position startpos");
        if !moves.is_empty() {
            position.push_str(" moves ");
            position.push_str(&moves.join(" "));
        }
        self.send(&position)?;
        self.send(&format!("go perft {depth}"))?;
        let lines = self.read_until(|line| line.starts_with("Nodes searched"))?;
        Ok(lines
            .iter()
            .filter_map(|line| {
                let (name, count) = line.split_once(": ")?;
                let count = count.parse().ok()?;
                (!name.contains(' ')).then(|| (name.to_string(), count))
            })
            .collect())
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.send("quit");
        let _ = self.child.wait();
    }
}

/// What a comparison covered.
#[derive(Debug, Default, Clone, Copy)]
pub struct Report {
    pub games: usize,
    pub positions: usize,
    /// Move sequences counted by the deeper checks.
    pub sequences: u64,
}

/// A small deterministic random number generator, so every run plays the same games.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

pub fn load(file: &str) -> Result<Program, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(file);
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    tempo::load(&text).map_err(|_| format!("{file} has errors"))
}

/// Plays `games` random games of `file` and checks every position against the engine.
/// Every `deep_every` moves, perft to `depth` must match too.
pub fn compare(
    file: &str,
    variant: &str,
    games: usize,
    depth: u32,
    deep_every: usize,
) -> Result<Report, String> {
    let program = load(file)?;
    let vm = Vm::new(&program)?;
    let mut engine = Engine::start(variant)?;
    let mut rng = Rng(0x7e3a_19c5_0b2d_f481 ^ variant.len() as u64);
    let mut report = Report::default();
    for game in 0..games {
        let mut pos = vm.start_position();
        let mut played: Vec<String> = Vec::new();
        for ply in 0..200 {
            let at = || format!("{variant}, game {game}, after: {}", played.join(" "));
            let moves = vm.legal_moves(&pos);
            let mut ours: Vec<String> = moves.iter().map(|m| vm.move_name(m)).collect();
            let mut theirs: Vec<String> = engine
                .divide(&played, 1)?
                .into_iter()
                .map(|(name, _)| name)
                .collect();
            ours.sort();
            theirs.sort();
            if ours != theirs {
                let only = |a: &[String], b: &[String]| -> Vec<String> {
                    a.iter().filter(|m| !b.contains(m)).cloned().collect()
                };
                return Err(format!(
                    "{}\n  only Tempo: {:?}\n  only Fairy-Stockfish: {:?}",
                    at(),
                    only(&ours, &theirs),
                    only(&theirs, &ours)
                ));
            }
            report.positions += 1;
            if ply % deep_every == 0 && !moves.is_empty() {
                let expected: u64 = engine.divide(&played, depth)?.iter().map(|(_, n)| n).sum();
                let got = vm.perft(&pos, depth);
                if got != expected {
                    return Err(format!(
                        "{}\n  perft {depth}: Tempo {got}, Fairy-Stockfish {expected}",
                        at()
                    ));
                }
                report.sequences += got;
            }
            if moves.is_empty() {
                break;
            }
            // Lean toward captures and promotions, where the variants differ most.
            let special: Vec<usize> = (0..moves.len())
                .filter(|&i| moves[i].capture || moves[i].promotion.is_some())
                .collect();
            let i = if !special.is_empty() && rng.below(2) == 0 {
                special[rng.below(special.len())]
            } else {
                rng.below(moves.len())
            };
            played.push(vm.move_name(&moves[i]));
            pos = vm.make(&pos, &moves[i]);
        }
        report.games += 1;
    }
    Ok(report)
}
