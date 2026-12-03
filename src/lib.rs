//! Veer's translator: it reads a Veer program, finds its mistakes, and writes it as Luau.
//!
//! The steps, each in its own file:
//!
//! 1. [`lexer`] cuts the text into tokens (words, numbers, text, signs).
//! 2. [`parser`] builds the program's shape ([`ast`]) from the tokens.
//! 3. [`checker`] looks for mistakes the shape alone can't show, and works out each value's type.
//! 4. [`luau`] writes the checked program as Luau.
//!
//! With the `run` feature (on by default), [`run`] runs that Luau too, [`debug`] runs it
//! while an editor watches and steers it, and [`reload`] puts new code into it while it runs.
//!
//! An engine can use [`translate`] alone and run the Luau itself, loading [`luau::RUNTIME`]
//! first; [`run`] shows how.

pub mod ast;
pub mod checker;
#[cfg(feature = "run")]
pub mod debug;
pub mod format;
#[cfg(feature = "run")]
pub mod host;
pub mod info;
pub mod lexer;
pub mod luau;
pub mod mistake;
pub mod parser;
pub mod project;
pub mod reload;
#[cfg(feature = "run")]
pub mod run;
pub mod token;
pub mod walk;
pub mod words;

pub use mistake::{Mistake, Pos};

/// The Luau that Veer runs on (the `mlua` crate), for a host using [`host`]: the host's `Lua`,
/// `Table` and `Function` must be these very ones. Write `veer::mlua::Lua`, and never add a
/// `mlua` of your own to Cargo.toml: two copies of `mlua` can't be built into one program, as
/// each carries its own Luau.
#[cfg(feature = "run")]
pub use mlua;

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

/// The program written as Luau, or every mistake that stops it from being written. It's a
/// program of one file: an `import` in it is a mistake, since there's no other file to bring
/// anything in from. [`project::translate`] translates a program of several files.
///
/// The Luau keeps each statement on the same line number as in the Veer file, so a problem
/// Luau finds while running names the right Veer line.
pub fn translate(source: &str) -> Result<String, Vec<Mistake>> {
    let mut none = project::InMemory::default();
    // Named `main`, as the file a game starts from, so it may start with `strict;`.
    let built = project::translate("program.vr", "main", source, &mut none, false);
    built
        .result
        .map(|t| t.chunks.into_iter().next().unwrap_or_default())
}
