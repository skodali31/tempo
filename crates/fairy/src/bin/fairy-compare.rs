//! Compares every example game with Fairy-Stockfish.
//!
//! Usage: `fairy-compare [--games N] [--depth D]`. Needs `fairy-stockfish` on the `PATH`.

use std::process::ExitCode;
use std::time::Instant;

use tempo_fairy::{GAMES, compare};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let option = |name: &str, default: usize| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    };
    let games = option("--games", 200);
    let depth = option("--depth", 3) as u32;

    println!("{games} random games per variant, perft {depth} every 10 moves\n");
    println!(
        "{:<18} {:>7} {:>10} {:>14} {:>9}",
        "game", "games", "positions", "deep counts", "seconds"
    );
    let mut failed = false;
    for &(file, variant) in GAMES {
        let start = Instant::now();
        match compare(file, variant, games, depth, 10) {
            Ok(r) => println!(
                "{variant:<18} {:>7} {:>10} {:>14} {:>9.1}",
                r.games,
                r.positions,
                r.sequences,
                start.elapsed().as_secs_f64()
            ),
            Err(e) => {
                println!("{variant:<18} MISMATCH\n{e}");
                failed = true;
            }
        }
    }
    if failed {
        ExitCode::FAILURE
    } else {
        println!("\nTempo and Fairy-Stockfish agree on every position.");
        ExitCode::SUCCESS
    }
}
