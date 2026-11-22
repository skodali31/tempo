//! The `tempo` command.
//!
//!   tempo check FILE...   check rules files and report any problems

use std::process::ExitCode;

const USAGE: &str = "usage: tempo check FILE...";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.split_first() {
        Some((cmd, files)) if cmd == "check" && !files.is_empty() => {
            let mut ok = true;
            for path in files {
                ok &= check_file(path);
            }
            if ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::FAILURE
        }
    }
}

fn check_file(path: &str) -> bool {
    let source = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("error: can't read {path}: {e}");
            return false;
        }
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
            for e in &errors {
                eprintln!("{}\n", e.render(&source, path));
            }
            let s = if errors.len() == 1 { "" } else { "s" };
            eprintln!("{path}: {} problem{s}", errors.len());
            false
        }
    }
}
