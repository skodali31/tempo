//! Tempo: a language for chess variants.
//!
//! A rules file goes through three steps here:
//!
//! 1. [`lexer`] splits the text into words, numbers, and punctuation.
//! 2. [`parser`] builds a syntax tree ([`ast`]) that mirrors the file.
//! 3. [`check`] makes sure the rules make sense and produces [`check::Rules`].
//!
//! Any problem comes back as a [`Diagnostic`] pointing at the exact line and column.

pub mod ast;
pub mod check;
pub mod diagnostic;
pub mod lexer;
pub mod parser;

pub use check::Rules;
pub use diagnostic::Diagnostic;

/// Parses and checks a rules file. On failure, returns every problem found, in order.
pub fn compile(source: &str) -> Result<Rules, Vec<Diagnostic>> {
    let file = parser::parse(source).map_err(|d| vec![d])?;
    check::check(&file)
}
