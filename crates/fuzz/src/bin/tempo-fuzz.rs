//! Runs the fuzzer.
//!
//! Usage: `tempo-fuzz [--cases N] [--seed S]`. Each case is one random game checked for
//! agreement, plus a few mangled files checked for crashes. A failure prints the seed and
//! the rules file, so it can be replayed with `--seed`.

use std::fs;
use std::path::Path;
use std::process::ExitCode;
use std::sync::Mutex;
use std::time::Instant;

use tempo_fuzz::{Rng, compare_modes, exercise, mutate, random_rules};

/// The file being tried, printed if it crashes Tempo.
static CURRENT: Mutex<String> = Mutex::new(String::new());

fn trying(label: &str, source: &str) {
    if let Ok(mut current) = CURRENT.lock() {
        *current = format!("{label}\n---\n{source}\n---");
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let option = |name: &str, default: u64| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    };
    let cases = option("--cases", 2_000);
    let first = option("--seed", 0);

    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Ok(current) = CURRENT.lock() {
            eprintln!("\nTempo crashed on {current}");
        }
        default_hook(info);
    }));

    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut originals: Vec<String> = fs::read_dir(&examples)
        .map(|dir| {
            dir.filter_map(|e| e.ok())
                .filter(|e| e.path().extension().is_some_and(|x| x == "tempo"))
                .filter_map(|e| fs::read_to_string(e.path()).ok())
                .collect()
        })
        .unwrap_or_default();
    originals.sort();

    let started = Instant::now();
    let (mut valid, mut mangled, mut accepted, mut positions, mut sequences) = (0, 0, 0, 0, 0);
    for seed in first..first + cases {
        let source = random_rules(seed, 256);
        trying(&format!("random game, seed {seed}"), &source);
        let Some(program) = exercise(&source) else {
            eprintln!("seed {seed}: the generator wrote a file the checker rejects:\n{source}");
            for e in tempo::load(&source).err().unwrap_or_default() {
                eprintln!("{}", e.render(&source, "fuzz.tempo"));
            }
            return ExitCode::FAILURE;
        };
        valid += 1;
        match compare_modes(&program, seed, 3) {
            Ok(c) => {
                positions += c.positions;
                sequences += c.sequences;
            }
            Err(e) => {
                eprintln!("seed {seed}: {e}\n---\n{source}---");
                return ExitCode::FAILURE;
            }
        }

        let mut rng = Rng::new(seed);
        for _ in 0..4 {
            let base = if originals.is_empty() || rng.chance(50) {
                &source
            } else {
                rng.pick(&originals)
            };
            let broken = mutate(base, &mut rng);
            trying(&format!("mangled file, seed {seed}"), &broken);
            mangled += 1;
            if exercise(&broken).is_some() {
                accepted += 1;
            }
        }
    }
    println!(
        "{valid} random games: the two modes agree on {positions} positions and {sequences} \
         perft move sequences"
    );
    println!(
        "{mangled} mangled files: no crashes ({accepted} were still valid, the rest got error \
         messages)"
    );
    println!("{:.1} seconds", started.elapsed().as_secs_f64());
    ExitCode::SUCCESS
}
