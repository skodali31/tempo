//! A short fuzzing run as part of the normal tests. `cargo run --release --bin tempo-fuzz`
//! runs a longer one.

use std::panic;

use tempo_fuzz::{Rng, compare_modes, exercise, mutate, random_rules};

#[test]
fn random_games_pass_the_checker_and_the_modes_agree() {
    for seed in 0..150 {
        let source = random_rules(seed, 256);
        let program = exercise(&source)
            .unwrap_or_else(|| panic!("seed {seed}: the checker rejects\n{source}"));
        if let Err(e) = compare_modes(&program, seed, 2) {
            panic!("seed {seed}: {e}\n{source}");
        }
    }
}

#[test]
fn mangled_files_never_crash() {
    let examples = [
        include_str!("../../../examples/chess.tempo"),
        include_str!("../../../examples/atomic.tempo"),
    ];
    for seed in 0..1_000 {
        let mut rng = Rng::new(seed);
        let random = random_rules(seed, 256);
        let base = if seed % 3 == 0 {
            random.as_str()
        } else {
            examples[rng.below(examples.len())]
        };
        let broken = mutate(base, &mut rng);
        let result = panic::catch_unwind(|| exercise(&broken));
        assert!(result.is_ok(), "seed {seed} crashed Tempo on:\n{broken}");
    }
}
