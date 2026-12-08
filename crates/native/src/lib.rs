//! The example games, turned into Rust by Tempo's code generator when this crate builds.
//! Each module is the generated file for one game; see `tempo::codegen`. The `random`
//! modules are random games written by the fuzzer, compiled the same way for testing.

macro_rules! game {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        #[allow(dead_code, clippy::all)]
        pub mod $name {
            include!(concat!(env!("OUT_DIR"), "/", stringify!($name), ".rs"));
        }
    };
}

game!(chess, "Standard chess, from `examples/chess.tempo`.");
game!(
    king_of_the_hill,
    "King of the Hill, from `examples/king_of_the_hill.tempo`."
);
game!(antichess, "Antichess, from `examples/antichess.tempo`.");
game!(atomic, "Atomic chess, from `examples/atomic.tempo`.");
game!(
    hillside_scramble,
    "Hillside Scramble, from `examples/hillside_scramble.tempo`."
);

/// Random games from the fuzzer: `random::randomN` is the game with seed
/// `tempo_fuzz::COMPILED_FIRST_SEED + N`.
pub mod random {
    include!(concat!(env!("OUT_DIR"), "/random_modules.rs"));
}
