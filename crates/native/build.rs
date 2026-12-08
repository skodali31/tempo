//! Generates Rust code with `tempo::codegen` for each example game, and for random games
//! written by the fuzzer.

use std::path::Path;
use std::{env, fs};

const GAMES: [(&str, &str); 5] = [
    ("chess", "chess.tempo"),
    ("king_of_the_hill", "king_of_the_hill.tempo"),
    ("antichess", "antichess.tempo"),
    ("atomic", "atomic.tempo"),
    ("hillside_scramble", "hillside_scramble.tempo"),
];

fn main() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let out = env::var("OUT_DIR").unwrap();
    for (module, file) in GAMES {
        let path = examples.join(file);
        println!("cargo::rerun-if-changed={}", path.display());
        let source = fs::read_to_string(&path).unwrap();
        let program = tempo::load(&source)
            .unwrap_or_else(|_| panic!("{file} has errors; run `tempo check` on it"));
        let code = tempo::codegen::generate(&program).unwrap();
        fs::write(Path::new(&out).join(format!("{module}.rs")), code).unwrap();
    }
    // The random games, plus two lists naming them: one declares their modules, the
    // other runs the tests' `check!` macro on each.
    let (mut modules, mut tests) = (String::new(), String::from("check!(\n"));
    for i in 0..tempo_fuzz::COMPILED_GAMES {
        let seed = tempo_fuzz::COMPILED_FIRST_SEED + i;
        let source = tempo_fuzz::random_rules(seed, 64);
        let program = tempo::load(&source)
            .unwrap_or_else(|_| panic!("random game {seed} has errors:\n{source}"));
        let code = tempo::codegen::generate(&program).unwrap();
        fs::write(Path::new(&out).join(format!("random{i}.rs")), code).unwrap();
        modules.push_str(&format!(
            "game!(random{i}, \"Random game {i}, seed {seed}.\");\n"
        ));
        tests.push_str(&format!("    random{i} = {i},\n"));
    }
    tests.push_str(");\n");
    fs::write(Path::new(&out).join("random_modules.rs"), modules).unwrap();
    fs::write(Path::new(&out).join("random_tests.rs"), tests).unwrap();
}
