//! Perft command line.
//!
//!   perft [--fen FEN] [--divide] DEPTH   count nodes from a position
//!   perft bench [--quick]                run every reference position and report speed

use std::process::ExitCode;
use std::time::Instant;

use tempo_baseline::Position;
use tempo_baseline::reference::POSITIONS;

const USAGE: &str = "usage:
  perft [--fen FEN] [--divide] DEPTH   count nodes from a position (default: start)
  perft bench [--quick]                check every reference position and report nodes/s";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None => fail(USAGE),
        Some("-h" | "--help") => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Some("bench") => bench(args[1..].iter().any(|a| a == "--quick")),
        Some(_) => run(&args),
    }
}

fn fail(msg: &str) -> ExitCode {
    eprintln!("{msg}");
    ExitCode::FAILURE
}

fn run(args: &[String]) -> ExitCode {
    let mut fen = Position::START_FEN.to_string();
    let mut divide = false;
    let mut depth = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--fen" => match it.next() {
                Some(f) => fen.clone_from(f),
                None => return fail("--fen needs a value"),
            },
            "--divide" => divide = true,
            other => match other.parse::<u32>() {
                Ok(d) => depth = Some(d),
                Err(_) => return fail(&format!("unknown argument '{other}'\n{USAGE}")),
            },
        }
    }
    let Some(depth) = depth else {
        return fail(USAGE);
    };
    let mut pos = match Position::from_fen(&fen) {
        Ok(pos) => pos,
        Err(e) => return fail(&format!("invalid FEN: {e}")),
    };

    let start = Instant::now();
    let nodes = if divide && depth > 0 {
        let mut total = 0;
        for (m, n) in pos.divide(depth) {
            println!("{m}: {n}");
            total += n;
        }
        println!();
        total
    } else {
        pos.perft(depth)
    };
    let secs = start.elapsed().as_secs_f64();
    println!(
        "nodes {nodes}  time {secs:.3}s  {:.1} Mnodes/s",
        nodes as f64 / secs / 1e6
    );
    ExitCode::SUCCESS
}

fn bench(quick: bool) -> ExitCode {
    println!(
        "{:<10} {:>5} {:>12} {:>9} {:>9}  result",
        "position", "depth", "nodes", "seconds", "Mnodes/s"
    );
    let (mut total_nodes, mut total_secs, mut all_ok) = (0u64, 0f64, true);
    for case in POSITIONS {
        let depth = case.nodes.len() - usize::from(quick);
        let expected = case.nodes[depth - 1];
        let mut pos = Position::from_fen(case.fen).expect("reference FEN is valid");
        let start = Instant::now();
        let nodes = pos.perft(depth as u32);
        let secs = start.elapsed().as_secs_f64();
        let ok = nodes == expected;
        all_ok &= ok;
        total_nodes += nodes;
        total_secs += secs;
        println!(
            "{:<10} {:>5} {:>12} {:>9.3} {:>9.1}  {}",
            case.name,
            depth,
            nodes,
            secs,
            nodes as f64 / secs / 1e6,
            if ok {
                "ok".to_string()
            } else {
                format!("MISMATCH (expected {expected})")
            }
        );
    }
    println!(
        "{:<10} {:>5} {:>12} {:>9.3} {:>9.1}",
        "total",
        "",
        total_nodes,
        total_secs,
        total_nodes as f64 / total_secs / 1e6
    );
    if all_ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
