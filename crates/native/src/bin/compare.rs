//! Speed comparison: the same chess perft run by all three of Tempo's modes and the
//! hand-written engine, on every standard test position.
//!
//!   compare [--quick] [--gate]
//!
//! Each position is searched to the deepest depth under a node limit (5 million, or
//! 500 thousand with `--quick`). Every mode must reach the published counts; the run
//! stops with an error if one doesn't.
//!
//! With `--gate`, as in CI, the modes take turns for three rounds and each keeps its best
//! time, and the run fails if a mode is far too slow next to the others (see [`GATES`]).
//! These are safety floors only: on CI's machines the ratios between modes swing by a
//! third from run to run. Catching smaller slowdowns is the job of
//! `scripts/speed-vs-parent.py`, which times this commit against the one before it.

use std::process::ExitCode;
use std::time::Instant;

use tempo::Vm;
use tempo_baseline::reference::POSITIONS;
use tempo_native::chess;

/// The smallest speed ratios `--gate` accepts: (faster mode, slower mode, ratio). On an
/// Apple M1 they're about 10, 1.8, and 1.0; on CI's machines they've ranged over 11 to
/// 14, 1.2 to 1.4, and 0.7 to 1.0.
const GATES: [(usize, usize, f64); 3] = [
    (VM, INTERP, 6.0),
    (GENERATED, VM, 1.0),
    (GENERATED, BASELINE, 0.5),
];

// The modes, in the order they run.
const INTERP: usize = 0;
const VM: usize = 1;
const GENERATED: usize = 2;
const BASELINE: usize = 3;

const CHESS: &str = include_str!("../../../../examples/chess.tempo");

fn main() -> ExitCode {
    let quick = std::env::args().any(|a| a == "--quick");
    let gate = std::env::args().any(|a| a == "--gate");
    let rounds = if gate { 3 } else { 1 };
    let limit = if quick { 500_000 } else { 5_000_000 };
    let program = tempo::load(CHESS).expect("examples/chess.tempo has errors");
    let vm = Vm::new(&program).expect("chess fits the VM");

    // The deepest depth under the limit for each position, with its published count.
    let cases: Vec<(&str, &str, u32, u64)> = POSITIONS
        .iter()
        .filter_map(|c| {
            let i = c.nodes.iter().rposition(|&n| n <= limit)?;
            Some((c.name, c.fen, i as u32 + 1, c.nodes[i]))
        })
        .collect();

    type Run<'a> = Box<dyn Fn(&str, u32) -> u64 + 'a>;
    let modes: Vec<(&str, Run)> = vec![
        (
            "Tempo, simple mode (interpreter)",
            Box::new(|fen, d| program.perft(&program.position_from_fen(fen).unwrap(), d)),
        ),
        (
            "Tempo, faster mode (VM)",
            Box::new(|fen, d| vm.perft(&vm.position_from_fen(fen).unwrap(), d)),
        ),
        (
            "Tempo, generated Rust code",
            Box::new(|fen, d| {
                let pos = program.position_from_fen(fen).unwrap();
                let cells: Vec<Option<(u8, u8)>> = (0..64)
                    .map(|sq| pos.at(sq).map(|(s, p)| (s.index() as u8, p)))
                    .collect();
                let pos = chess::Position::from_cells(
                    &cells,
                    pos.side_to_move().index() as u8,
                    pos.castling_rights(),
                    pos.en_passant(),
                );
                chess::perft(&pos, d)
            }),
        ),
        (
            "Hand-written engine",
            Box::new(|fen, d| tempo_baseline::Position::from_fen(fen).unwrap().perft(d)),
        ),
    ];

    let total: u64 = cases.iter().map(|c| c.3).sum();
    println!(
        "{} positions, {:.1} million move sequences per mode\n",
        cases.len(),
        total as f64 / 1e6
    );
    println!("{:<34} {:>12} {:>14}", "mode", "seconds", "M positions/s");
    // Taking turns spreads any slow patch of the machine over every mode.
    let mut secs = vec![f64::INFINITY; modes.len()];
    for _ in 0..rounds {
        for (i, (name, run)) in modes.iter().enumerate() {
            let start = Instant::now();
            for &(case, fen, depth, expected) in &cases {
                let got = run(fen, depth);
                if got != expected {
                    eprintln!("{name}: {case} at depth {depth} gave {got}, expected {expected}");
                    return ExitCode::FAILURE;
                }
            }
            secs[i] = secs[i].min(start.elapsed().as_secs_f64());
        }
    }
    let speeds: Vec<f64> = secs.iter().map(|s| total as f64 / s / 1e6).collect();
    for (i, (name, _)) in modes.iter().enumerate() {
        println!("{name:<34} {:>12.3} {:>14.2}", secs[i], speeds[i]);
    }
    println!(
        "\nVM vs interpreter: {:.1}x   generated vs VM: {:.1}x   generated vs hand-written: {:.2}x",
        speeds[VM] / speeds[INTERP],
        speeds[GENERATED] / speeds[VM],
        speeds[GENERATED] / speeds[BASELINE]
    );
    if !gate {
        return ExitCode::SUCCESS;
    }
    let mut ok = true;
    for (fast, slow, least) in GATES {
        let ratio = speeds[fast] / speeds[slow];
        if ratio < least {
            ok = false;
            eprintln!(
                "too slow: {} is {ratio:.2}x {}, below the {least}x it must reach",
                modes[fast].0, modes[slow].0
            );
        }
    }
    if ok {
        println!("Speed gate passed.");
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
