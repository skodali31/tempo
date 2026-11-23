//! Generates Rust code for each example game with `tempo::codegen`.

use std::path::Path;
use std::{env, fs};

const GAMES: [(&str, &str); 4] = [
    ("chess", "chess.tempo"),
    ("king_of_the_hill", "king_of_the_hill.tempo"),
    ("antichess", "antichess.tempo"),
    ("atomic", "atomic.tempo"),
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
}
