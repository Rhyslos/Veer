//! The parser builds a program's shape from its tokens. When something doesn't fit, it says
//! what and where, skips to the end of that statement, and carries on, so every mistake in a
//! file is found in one go.
//!
//! `statements.rs` reads statements and blocks; `values.rs` reads values (`hp + 1`, `"a"`);
//! `states.rs` reads states, `check` and the one-line check; `modules.rs` reads modules,
//! assemblies and `destroy`; `data.rs` reads data blocks, their values in `{ }`, and `attach`;
//! `time.rs` reads what reacts over time: `update`, `enter` and `exit`, events, `link`,
//! waiting, timers and `tween`.

mod data;
mod modules;
mod problems;
mod sharing;
mod statements;
mod states;
mod time;
mod values;

use crate::ast::{Block, Program};
use crate::mistake::{Mistakes, Pos};
use crate::token::Token;

pub fn parse(tokens: &[Token], mistakes: &mut Mistakes) -> Program {
    parse_file(tokens, 0, mistakes)
}

/// The same, for file number `file` of a program made of several files.
pub fn parse_file(tokens: &[Token], file: usize, mistakes: &mut Mistakes) -> Program {
    let mut parser = Parser {
        file,
        tokens,
        at: 0,
        mistakes,
        resynced: false,
    };
    parser.file()
}

pub(crate) struct Parser<'t, 'm> {
    /// Which file of the program this is.
    file: usize,
    tokens: &'t [Token],
    at: usize,
    mistakes: &'m mut Mistakes,
    /// Set after a mistake that already left the parser at the start of the next statement,
    /// so nothing more is skipped.
    resynced: bool,
}

impl<'t> Parser<'t, '_> {
    fn peek(&self) -> Option<&'t Token> {
        self.tokens.get(self.at)
    }

    fn peek_at(&self, ahead: usize) -> Option<&'t Token> {
        self.tokens.get(self.at + ahead)
    }

    fn next(&mut self) -> Option<&'t Token> {
        let token = self.tokens.get(self.at);
        self.at += 1;
        token
    }

    fn at_sign(&self, sign: &str) -> bool {
        self.peek().is_some_and(|t| t.is_sign(sign))
    }

    fn at_word(&self, word: &str) -> bool {
        self.peek().is_some_and(|t| t.is_word(word))
    }

    /// Moves past `sign` if it's next.
    fn eat_sign(&mut self, sign: &str) -> bool {
        let found = self.at_sign(sign);
        if found {
            self.at += 1;
        }
        found
    }

    /// Just after the token before this one: where something missing would have gone.
    fn after_last(&self) -> Pos {
        match self.at.checked_sub(1).and_then(|i| self.tokens.get(i)) {
            Some(t) => Pos {
                column: t.last.column + 1,
                ..t.last
            },
            None => Pos::in_file(1, 1, self.file),
        }
    }

    /// Where to point at what's next: the next token when it's on the same line as the last
    /// one, or just after the last one when the line ended.
    fn here(&self) -> Pos {
        let after = self.after_last();
        match self.peek() {
            Some(t) if t.pos.line == after.line || self.at == 0 => t.pos,
            _ => after,
        }
    }

    /// With a type starting `ahead` tokens on: how many tokens ahead it ends. A type is a word
    /// (`int`, `Dog`), with its items' type in brackets for `Array(int)` and `Grid(int)`.
    fn type_end(&self, ahead: usize) -> Option<usize> {
        let word = match self.peek_at(ahead).map(|t| &t.kind) {
            Some(crate::token::Kind::Word(w)) => w,
            _ => return None,
        };
        let is_type =
            crate::ast::Type::from_word(word).is_some() || (!crate::words::is_veer_word(word));
        if !is_type {
            return None;
        }
        let mut at = ahead + 1;
        if (word == "Array" || word == "Grid") && self.peek_at(at).is_some_and(|t| t.is_sign("(")) {
            let mut depth = 0usize;
            loop {
                match self.peek_at(at) {
                    Some(t) if t.is_sign("(") => depth += 1,
                    Some(t) if t.is_sign(")") => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(at + 1);
                        }
                    }
                    Some(t) if t.is_sign(";") || t.is_sign("{") => return None,
                    None => return None,
                    _ => {}
                }
                at += 1;
            }
        }
        Some(at)
    }

    /// Adds a mistake and gives `None`, for `return self.fail(…)`.
    fn fail<T>(&mut self, pos: Pos, message: impl Into<String>) -> Option<T> {
        self.mistakes.add(pos, message);
        None
    }

    /// The statements of a whole file, which must end with `end`.
    fn file(&mut self) -> Program {
        let mut statements = Vec::new();
        let mut imports = Vec::new();
        let mut exports = Vec::new();
        let mut export_all = None;
        let program = |statements, end_line, imports, exports, export_all| Program {
            statements,
            end_line,
            imports,
            exports,
            export_all,
            imported_vars: Default::default(),
            strict_allowed: false,
            strict: false,
        };
        loop {
            match self.peek() {
                None => {
                    let line = self.tokens.last().map_or(1, |t| t.last.line);
                    self.mistakes.add_always(
                        Pos::in_file(line, 1, self.file),
                        "The file doesn't end with `end`. Every file ends with the word `end` \
                         on its last line.",
                    );
                    return program(statements, line, imports, exports, export_all);
                }
                Some(t) if t.is_word("end") => {
                    let end_line = t.pos.line;
                    self.at += 1;
                    self.after_end(end_line);
                    return program(statements, end_line, imports, exports, export_all);
                }
                Some(t) if t.is_sign("}") => {
                    self.mistakes.add(
                        t.pos,
                        "This `}` has no `{` before it that it closes. Take it out, or add \
                             the `{` it belongs to.",
                    );
                    self.at += 1;
                }
                Some(t) if t.is_word("export") => {
                    let start = self.at;
                    if let Some(statement) = self.export(&mut exports, &mut export_all) {
                        statements.push(statement);
                    } else if self.at == start + 1 && !std::mem::take(&mut self.resynced) {
                        self.skip_statement();
                    }
                }
                Some(t) if t.is_word("import") => {
                    let start = self.at;
                    match self.import() {
                        Some(import) => imports.push(import),
                        None => {
                            if self.at == start {
                                self.at += 1;
                            }
                            if !std::mem::take(&mut self.resynced) {
                                self.skip_statement();
                            }
                        }
                    }
                }
                Some(t) => {
                    // `strict;` goes before anything else in the file, imports too.
                    let late = t.is_word("strict") && self.at > 0;
                    if let Some(statement) = self.statement_or_skip() {
                        if late {
                            self.mistakes.add(
                                statement.pos(),
                                "`strict;` goes at the very top of `main.vr`, before anything \
                                 else, imports too, so it's seen at once. Move it up to the \
                                 first line.",
                            );
                        }
                        statements.push(statement);
                    }
                }
            }
        }
    }

    /// Nothing but spaces and comments may follow `end`.
    fn after_end(&mut self, end_line: usize) {
        let Some(t) = self.peek() else { return };
        let message = if t.is_sign(";") && t.pos.line == end_line {
            "`end` doesn't take a `;`: write it on its own, as `end`."
        } else {
            "There's more after `end`. `end` must be the last thing in the file, on its \
             last line."
        };
        self.mistakes.add(t.pos, message);
    }

    /// `{ statements }`, with the `{` next. `missing` is said when there's no `{`.
    fn block(&mut self, missing: &str) -> Option<Block> {
        let Some(open) = self.peek().filter(|t| t.is_sign("{")).map(|t| t.pos) else {
            let at = self.here();
            return self.fail(at, missing);
        };
        self.at += 1;
        let mut statements = Vec::new();
        loop {
            match self.peek() {
                None => {
                    return self.unclosed(open, statements);
                }
                Some(t) if t.is_word("end") => {
                    return self.unclosed(open, statements);
                }
                Some(t) if t.is_sign("}") => {
                    self.at += 1;
                    return Some(Block {
                        statements,
                        close: t.pos,
                    });
                }
                Some(_) => {
                    if let Some(statement) = self.statement_or_skip() {
                        statements.push(statement);
                    }
                }
            }
        }
    }

    fn unclosed(&mut self, open: Pos, statements: Vec<crate::ast::Statement>) -> Option<Block> {
        self.mistakes.add_always(
            open,
            format!(
                "The `{{` on line {} isn't closed: it needs a `}}` at the end of its block.",
                open.line
            ),
        );
        let close = self.after_last();
        Some(Block { statements, close })
    }

    /// After a mistake: skips to just past the next `;`, or past a whole `{ }` block (and any
    /// `or` blocks after it), so the next statement can be read on its own. Stops before `end`
    /// and before a `}` that closes the block around this statement.
    fn skip_statement(&mut self) {
        let mut depth = 0usize;
        while let Some(t) = self.peek() {
            if t.is_word("end") {
                return;
            }
            if t.is_sign("}") {
                if depth == 0 {
                    return;
                }
                depth -= 1;
                self.at += 1;
                if depth == 0 && !self.at_word("or") {
                    return;
                }
                continue;
            }
            self.at += 1;
            if t.is_sign("{") {
                depth += 1;
            } else if t.is_sign(";") && depth == 0 {
                return;
            }
        }
    }

    /// The `;` that ends a statement. A missing one is reported just after the statement.
    fn semicolon(&mut self) -> Option<()> {
        if self.eat_sign(";") {
            return Some(());
        }
        let after = self.after_last();
        match self.peek() {
            Some(t) if t.pos.line == after.line && !t.is_word("end") => {
                let message = values::unexpected(t).unwrap_or_else(|| {
                    "A `;` is missing at the end of this statement. Every statement ends with `;`."
                        .to_string()
                });
                let at = if message.starts_with("A `;` is missing") {
                    after
                } else {
                    t.pos
                };
                self.fail(at, message)
            }
            _ => {
                self.mistakes.add(
                    after,
                    "A `;` is missing at the end of this statement. Every statement ends with `;`.",
                );
                // The statement itself was fine; carry on from the next line.
                Some(())
            }
        }
    }
}
