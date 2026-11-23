//! The `tempo` command.
//!
//!   tempo check FILE...                          check rules files and report problems
//!   tempo gen FILE [-o OUT]                      turn a rules file into Rust code
//!   tempo perft FILE DEPTH [--fen FEN] [--divide] [--mode vm|interp]
//!                                                count move sequences

use std::process::ExitCode;
use std::time::Instant;

const USAGE: &str = "usage:
  tempo check FILE...                           check rules files and report any problems
  tempo gen FILE [-o OUT]                       turn a rules file into Rust code (printed,
                                                or written to OUT)
  tempo perft FILE DEPTH [--fen FEN] [--divide] [--mode vm|interp]
                                                count move sequences to DEPTH
                                                (vm is the faster mode and the default)";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let ok = match args.split_first() {
        Some((cmd, files)) if cmd == "check" && !files.is_empty() => {
            // Check every file, even after one fails.
            let results: Vec<bool> = files.iter().map(|path| check_file(path)).collect();
            results.into_iter().all(|ok| ok)
        }
        Some((cmd, rest)) if cmd == "perft" => perft(rest),
        Some((cmd, rest)) if cmd == "gen" => generate(rest),
        _ => {
            eprintln!("{USAGE}");
            false
        }
    };
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn read(path: &str) -> Option<String> {
    std::fs::read_to_string(path)
        .map_err(|e| eprintln!("error: can't read {path}: {e}"))
        .ok()
}

fn report(path: &str, source: &str, errors: &[tempo::Diagnostic]) {
    for e in errors {
        eprintln!("{}\n", e.render(source, path));
    }
    let s = if errors.len() == 1 { "" } else { "s" };
    eprintln!("{path}: {} problem{s}", errors.len());
}

fn check_file(path: &str) -> bool {
    let Some(source) = read(path) else {
        return false;
    };
    match tempo::compile(&source) {
        Ok(rules) => {
            println!(
                "{path}: ok ({}, {} by {} board, {} pieces)",
                rules.name,
                rules.width,
                rules.height,
                rules.pieces.len()
            );
            true
        }
        Err(errors) => {
            report(path, &source, &errors);
            false
        }
    }
}

fn generate(args: &[String]) -> bool {
    let (path, out) = match args {
        [path] => (path, None),
        [path, flag, out] if flag == "-o" => (path, Some(out)),
        _ => {
            eprintln!("{USAGE}");
            return false;
        }
    };
    let Some(source) = read(path) else {
        return false;
    };
    let game = match tempo::load(&source) {
        Ok(game) => game,
        Err(errors) => {
            report(path, &source, &errors);
            return false;
        }
    };
    let code = match tempo::codegen::generate(&game) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e}");
            return false;
        }
    };
    match out {
        None => {
            print!("{code}");
            true
        }
        Some(out) => match std::fs::write(out, code) {
            Ok(()) => {
                eprintln!("wrote {out}");
                true
            }
            Err(e) => {
                eprintln!("error: can't write {out}: {e}");
                false
            }
        },
    }
}

fn perft(args: &[String]) -> bool {
    let (mut path, mut depth, mut fen, mut divide) = (None, None, None, false);
    let mut mode = "vm".to_string();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--fen" => fen = it.next().cloned(),
            "--divide" => divide = true,
            "--mode" => mode = it.next().cloned().unwrap_or_default(),
            other if path.is_none() => path = Some(other.to_string()),
            other => match other.parse::<u32>() {
                Ok(d) => depth = Some(d),
                Err(_) => {
                    eprintln!("unknown argument '{other}'\n{USAGE}");
                    return false;
                }
            },
        }
    }
    let (Some(path), Some(depth)) = (path, depth) else {
        eprintln!("{USAGE}");
        return false;
    };
    let Some(source) = read(&path) else {
        return false;
    };
    let game = match tempo::load(&source) {
        Ok(game) => game,
        Err(errors) => {
            report(&path, &source, &errors);
            return false;
        }
    };
    match mode.as_str() {
        "interp" => {
            let pos = match &fen {
                Some(f) => game.position_from_fen(f),
                None => Ok(game.start_position()),
            };
            run_perft(
                pos,
                depth,
                divide,
                |pos, d| game.perft(pos, d),
                |pos| {
                    game.legal_moves(pos)
                        .iter()
                        .map(|m| (game.move_name(m), game.make(pos, m)))
                        .collect()
                },
            )
        }
        "vm" => {
            let vm = match tempo::Vm::new(&game) {
                Ok(vm) => vm,
                Err(e) => {
                    eprintln!("error: {e}");
                    return false;
                }
            };
            let pos = match &fen {
                Some(f) => vm.position_from_fen(f),
                None => Ok(vm.start_position()),
            };
            run_perft(
                pos,
                depth,
                divide,
                |pos, d| vm.perft(pos, d),
                |pos| {
                    vm.legal_moves(pos)
                        .iter()
                        .map(|m| (vm.move_name(m), vm.make(pos, m)))
                        .collect()
                },
            )
        }
        other => {
            eprintln!("unknown mode '{other}', expected vm or interp\n{USAGE}");
            false
        }
    }
}

/// Runs perft with either backend: `count` counts from a position, and `children`
/// lists each legal move's name and resulting position for `--divide`.
fn run_perft<P>(
    pos: Result<P, String>,
    depth: u32,
    divide: bool,
    count: impl Fn(&P, u32) -> u64,
    children: impl Fn(&P) -> Vec<(String, P)>,
) -> bool {
    let pos = match pos {
        Ok(pos) => pos,
        Err(e) => {
            eprintln!("error: invalid FEN: {e}");
            return false;
        }
    };
    let start = Instant::now();
    let nodes = if divide && depth > 0 {
        let mut total = 0;
        for (name, child) in children(&pos) {
            let n = count(&child, depth - 1);
            println!("{name}: {n}");
            total += n;
        }
        println!();
        total
    } else {
        count(&pos, depth)
    };
    let secs = start.elapsed().as_secs_f64();
    println!(
        "nodes {nodes}  time {secs:.3}s  {:.2} Mnodes/s",
        nodes as f64 / secs / 1e6
    );
    true
}
