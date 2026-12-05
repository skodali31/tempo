//! Tempo: a language for chess variants.
//!
//! A rules file goes through these steps:
//!
//! 1. [`lexer`] splits the text into words, numbers, and punctuation.
//! 2. [`parser`] builds a syntax tree ([`ast`]) that mirrors the file.
//! 3. [`check`] makes sure the rules make sense and produces [`check::Rules`].
//! 4. [`ir`] lowers the rules into simple move atoms that every backend runs.
//! 5. [`interp`] generates moves from the atoms, simply and slowly.
//! 6. [`vm`] compiles the atoms into instructions for a faster virtual machine.
//! 7. [`codegen`] turns the atoms into standalone Rust source, the fastest mode.
//!
//! [`game::Game`] plays a game on the interpreter and keeps the history that draws by
//! repetition and the fifty-move rule depend on, and [`search`] picks moves for a
//! computer opponent.
//!
//! Any problem in steps 1 to 3 comes back as a [`Diagnostic`] pointing at the exact line
//! and column.

pub mod ast;
pub mod check;
pub mod codegen;
pub mod diagnostic;
pub mod game;
pub mod interp;
pub mod ir;
pub mod lexer;
pub mod parser;
pub mod search;
pub mod vm;

pub use check::Rules;
pub use diagnostic::Diagnostic;
pub use ir::Program;
pub use vm::Vm;

/// Parses and checks a rules file. On failure, returns every problem found, in order.
pub fn compile(source: &str) -> Result<Rules, Vec<Diagnostic>> {
    let file = parser::parse(source).map_err(|d| vec![d])?;
    check::check(&file)
}

/// Parses, checks, and lowers a rules file into a runnable program.
pub fn load(source: &str) -> Result<Program, Vec<Diagnostic>> {
    compile(source).map(|rules| ir::lower(&rules))
}
