//! Veer's translator: it reads a Veer program, finds its mistakes, and writes it as Luau.
//!
//! The steps, each in its own file:
//!
//! 1. [`lexer`] cuts the text into tokens (words, numbers, text, signs).
//! 2. [`parser`] builds the program's shape ([`ast`]) from the tokens.
//! 3. [`checker`] looks for mistakes the shape alone can't show, and works out each value's type.
//! 4. [`luau`] writes the checked program as Luau.
//!
//! With the `run` feature (on by default), [`run`] runs that Luau too.
//!
//! An engine can use [`translate`] alone and run the Luau itself, loading [`luau::RUNTIME`]
//! first; [`run`] shows how.

pub mod ast;
pub mod checker;
pub mod lexer;
pub mod luau;
pub mod mistake;
pub mod parser;
#[cfg(feature = "run")]
pub mod run;
pub mod token;
pub mod words;

pub use mistake::{Mistake, Pos};

/// Veer's version, as `veer --version` shows it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Every mistake in a program that can be found before running, in the order they appear.
/// An empty list means the program is ready to run.
pub fn check(source: &str) -> Vec<Mistake> {
    match translate(source) {
        Ok(_) => Vec::new(),
        Err(mistakes) => mistakes,
    }
}

/// The program written as Luau, or every mistake that stops it from being written.
///
/// The Luau keeps each statement on the same line number as in the Veer file, so a problem
/// Luau finds while running names the right Veer line.
pub fn translate(source: &str) -> Result<String, Vec<Mistake>> {
    let mut mistakes = mistake::Mistakes::default();
    let tokens = lexer::lex(source, &mut mistakes);
    let mut program = parser::parse(&tokens, &mut mistakes);
    checker::check(&mut program, &mut mistakes);
    if mistakes.is_empty() {
        Ok(luau::write(&program))
    } else {
        Err(mistakes.into_sorted())
    }
}
