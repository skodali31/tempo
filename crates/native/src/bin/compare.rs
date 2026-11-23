//! Speed comparison: the same chess perft run by all three of Tempo's modes and the
//! hand-written engine, on every standard test position.
//!
//!   compare [--quick]
//!
//! Each position is searched to the deepest depth under a node limit (5 million, or
//! 500 thousand with `--quick`). Every mode must reach the published counts; the run
//! stops with an error if one doesn't.

use std::process::ExitCode;
use std::time::Instant;

use tempo::Vm;
use tempo_baseline::reference::POSITIONS;
use tempo_native::chess;

const CHESS: &str = include_str!("../../../../examples/chess.tempo");

fn main() -> ExitCode {
    let quick = std::env::args().any(|a| a == "--quick");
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
    let mut speeds = Vec::new();
    for (name, run) in &modes {
        let start = Instant::now();
        for &(case, fen, depth, expected) in &cases {
            let got = run(fen, depth);
            if got != expected {
                eprintln!("{name}: {case} at depth {depth} gave {got}, expected {expected}");
                return ExitCode::FAILURE;
            }
        }
        let secs = start.elapsed().as_secs_f64();
        let speed = total as f64 / secs / 1e6;
        speeds.push(speed);
        println!("{name:<34} {secs:>12.3} {speed:>14.2}");
    }
    let [interp, vm_speed, generated, baseline] = speeds[..] else {
        unreachable!()
    };
    println!(
        "\nVM vs interpreter: {:.1}x   generated vs VM: {:.1}x   generated vs hand-written: {:.2}x",
        vm_speed / interp,
        generated / vm_speed,
        generated / baseline
    );
    ExitCode::SUCCESS
}
