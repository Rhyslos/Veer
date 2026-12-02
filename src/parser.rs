//! The parser builds a program's shape from its tokens. When something doesn't fit, it says
//! what and where, skips to the end of that statement, and carries on, so every mistake in a
//! file is found in one go.

use crate::ast::{Expr, ExprKind, Program, Statement};
use crate::mistake::{Mistakes, Pos};
use crate::token::{Kind, Token};
use crate::words::is_veer_word;

pub fn parse(tokens: &[Token], mistakes: &mut Mistakes) -> Program {
    let mut parser = Parser {
        tokens,
        at: 0,
        mistakes,
    };
    let statements = parser.file();
    Program { statements }
}

struct Parser<'t, 'm> {
    tokens: &'t [Token],
    at: usize,
    mistakes: &'m mut Mistakes,
}

/// Said whenever something this version can't do yet turns up.
const ONLY_PRINT: &str = "this version of Veer can only print( … ) so far";
const ONLY_TEXT_AND_NUMBERS: &str = "this version of Veer can only print text and numbers";

impl<'t> Parser<'t, '_> {
    fn peek(&self) -> Option<&'t Token> {
        self.tokens.get(self.at)
    }

    fn next(&mut self) -> Option<&'t Token> {
        let token = self.tokens.get(self.at);
        self.at += 1;
        token
    }

    /// The statements of a whole file, which must end with `end`.
    fn file(&mut self) -> Vec<Statement> {
        let mut statements = Vec::new();
        loop {
            match self.peek() {
                None => {
                    let line = self.tokens.last().map_or(1, |t| t.last.line);
                    self.mistakes.add_always(
                        Pos::new(line, 1),
                        "The file doesn't end with `end`. Every file ends with the word `end` \
                         on its last line.",
                    );
                    break;
                }
                Some(t) if t.is_word("end") => {
                    let end_line = t.pos.line;
                    self.at += 1;
                    self.after_end(end_line);
                    break;
                }
                Some(_) => {
                    if let Some(statement) = self.statement() {
                        statements.push(statement);
                    }
                }
            }
        }
        statements
    }

    /// Nothing but spaces and comments may follow `end`.
    fn after_end(&mut self, end_line: usize) {
        let Some(t) = self.peek() else { return };
        let message = if t.is_sign(";") && t.pos.line == end_line {
            "`end` doesn't take a `;`: write it on its own, as `end`.".to_string()
        } else {
            "There's more after `end`. `end` must be the last thing in the file, on its \
             last line."
                .to_string()
        };
        self.mistakes.add(t.pos, message);
    }

    fn statement(&mut self) -> Option<Statement> {
        let token = self.next()?.clone();
        match &token.kind {
            Kind::Word(w) if w == "print" => return self.print(token.pos),
            Kind::Sign(";") => {
                self.mistakes
                    .add(token.pos, "There's a `;` with no statement before it.");
                return None;
            }
            Kind::Word(w) if is_veer_word(w) => {
                let message = format!("`{w}` isn't ready yet: {ONLY_PRINT}.");
                self.mistakes.add(token.pos, message);
            }
            Kind::Word(w) => {
                let message = match capitals_of_known_word(w) {
                    Some(right) => format!(
                        "Veer doesn't know `{w}`. Capitals matter in names: write `{right}`."
                    ),
                    None => format!("Veer doesn't know `{w}`: {ONLY_PRINT}."),
                };
                self.mistakes.add(token.pos, message);
            }
            Kind::Text(_) => self.mistakes.add(
                token.pos,
                "A statement can't start with text. To show it, write print(\"…\");",
            ),
            Kind::Int(_) | Kind::Float(_) => self.mistakes.add(
                token.pos,
                "A statement can't start with a number. To show it, write print(…);",
            ),
            Kind::Sign(s) => self
                .mistakes
                .add(token.pos, format!("A statement can't start with `{s}`.")),
        }
        self.skip_statement();
        None
    }

    /// After a mistake: skips to just past the next `;`, or to `end`, so the next statement
    /// can be read on its own.
    fn skip_statement(&mut self) {
        while let Some(t) = self.peek() {
            if t.is_word("end") {
                return;
            }
            self.at += 1;
            if t.is_sign(";") {
                return;
            }
        }
    }

    /// `print(value, value, …);`, with `print` already read.
    fn print(&mut self, pos: Pos) -> Option<Statement> {
        let open = match self.peek() {
            Some(t) if t.is_sign("(") => t.pos,
            other => {
                let at = other
                    .filter(|t| t.pos.line == pos.line)
                    .map_or(pos, |t| t.pos);
                self.mistakes.add(
                    at,
                    "`print` needs brackets around what it shows: print(\"Hello\");",
                );
                self.skip_statement();
                return None;
            }
        };
        self.at += 1;
        let mut values = Vec::new();
        if self.peek().is_some_and(|t| t.is_sign(")")) {
            self.at += 1;
        } else {
            loop {
                let Some(value) = self.value(open) else {
                    self.skip_statement();
                    return None;
                };
                values.push(value);
                if !self.after_value(open)? {
                    break;
                }
            }
        }
        self.semicolon();
        Some(Statement::Print { pos, values })
    }

    /// What comes after a value in print( … ): true for `,` and another value, false for `)`.
    /// `None` after a mistake, with the statement skipped.
    fn after_value(&mut self, open: Pos) -> Option<bool> {
        let open_line = open.line;
        let token = self.peek().cloned();
        let message = match &token {
            Some(t) if t.is_sign(",") => {
                self.at += 1;
                if self.peek().is_some_and(|t| t.is_sign(")")) {
                    self.mistakes
                        .add(t.pos, "There's a `,` with nothing after it.");
                    self.at += 1;
                    self.semicolon();
                    return None;
                }
                return Some(true);
            }
            Some(t) if t.is_sign(")") => {
                self.at += 1;
                return Some(false);
            }
            Some(t) if t.is_sign(";") || t.is_word("end") || t.pos.line != open_line => {
                missing_bracket(open_line)
            }
            None => missing_bracket(open_line),
            Some(Token {
                kind: Kind::Text(_) | Kind::Int(_) | Kind::Float(_) | Kind::Word(_),
                ..
            }) => "Put a `,` between the values in print( … ).".to_string(),
            Some(Token {
                kind: Kind::Sign(s),
                ..
            }) => format!("`{s}` isn't ready yet: {ONLY_TEXT_AND_NUMBERS}."),
        };
        match &token {
            Some(t) if t.pos.line == open_line && !t.is_sign(";") && !t.is_word("end") => {
                self.mistakes.add(t.pos, message);
                self.skip_statement();
            }
            // The bracket was never closed, but the statement ended: carry on from the next one.
            _ => {
                self.mistakes.add(open, message);
                if self.peek().is_some_and(|t| t.is_sign(";")) {
                    self.at += 1;
                }
            }
        }
        None
    }

    /// One value to print: text, or a number with or without a `-` in front.
    fn value(&mut self, open: Pos) -> Option<Expr> {
        let token = self.peek()?.clone();
        let message = match &token.kind {
            Kind::Text(text) => {
                self.at += 1;
                return Some(Expr::new(ExprKind::Text(text.clone()), token.pos));
            }
            Kind::Int(_) | Kind::Float(_) => {
                self.at += 1;
                return Some(number(&token.kind, false, token.pos));
            }
            Kind::Sign("-") => match self.tokens.get(self.at + 1) {
                Some(
                    n @ Token {
                        kind: Kind::Int(_) | Kind::Float(_),
                        ..
                    },
                ) => {
                    self.at += 2;
                    return Some(number(&n.kind, true, token.pos));
                }
                _ => format!("`-` isn't ready yet: {ONLY_TEXT_AND_NUMBERS}."),
            },
            Kind::Sign(";") => missing_bracket(open.line),
            Kind::Word(w) if w == "end" => missing_bracket(open.line),
            Kind::Word(w) if w == "true" || w == "false" || w == "nothing" => {
                format!("`{w}` can't be printed yet: {ONLY_TEXT_AND_NUMBERS}.")
            }
            Kind::Word(w) if is_veer_word(w) => {
                format!("`{w}` isn't ready yet: {ONLY_TEXT_AND_NUMBERS}.")
            }
            Kind::Word(w) => format!("Veer doesn't know `{w}`: {ONLY_TEXT_AND_NUMBERS}."),
            Kind::Sign(s) => format!("`{s}` isn't ready yet: {ONLY_TEXT_AND_NUMBERS}."),
        };
        let at = if token.is_sign(";") || token.is_word("end") {
            open
        } else {
            token.pos
        };
        self.mistakes.add(at, message);
        None
    }

    /// The `;` that ends a statement. A missing one is reported just after the statement.
    fn semicolon(&mut self) {
        if self.peek().is_some_and(|t| t.is_sign(";")) {
            self.at += 1;
            return;
        }
        let last = self.tokens[self.at - 1].last;
        self.mistakes.add(
            Pos::new(last.line, last.column + 1),
            "A `;` is missing at the end of this statement. Every statement ends with `;`.",
        );
        // Something else on the same line can't be told apart from this statement: skip it.
        if self
            .peek()
            .is_some_and(|t| t.pos.line == last.line && !t.is_word("end"))
        {
            self.skip_statement();
        }
    }
}

fn number(kind: &Kind, negative: bool, pos: Pos) -> Expr {
    let kind = match *kind {
        Kind::Int(size) => ExprKind::Int { size, negative },
        Kind::Float(f) => ExprKind::Float(if negative { -f } else { f }),
        _ => unreachable!("number() is only given numbers"),
    };
    Expr::new(kind, pos)
}

fn missing_bracket(line: usize) -> String {
    format!("The `(` of print( on line {line} isn't closed: it needs a `)`.")
}

/// `Print` or `END` for `print` or `end`: the same word with other capitals.
fn capitals_of_known_word(word: &str) -> Option<&'static str> {
    ["print", "end"]
        .into_iter()
        .chain(crate::words::VEER_WORDS.iter().copied())
        .find(|known| known.eq_ignore_ascii_case(word))
}
