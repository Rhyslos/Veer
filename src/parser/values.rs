//! Values: numbers, text, names, calls, tools, and the signs between them.
//!
//! From the loosest to the tightest: `either` and the one-line check (`mood is? …`, read in
//! `states.rs`), `??`, `||`, `&&`, `not`, comparing and `in`, ranges (`..` and `by`), `+` and
//! `-`, `*` `/` and `%`, a `-` in front, and then tools and fields after a `.` (`hp.round()`,
//! `Mood.Calm`).

use super::Parser;
use crate::ast::{Arg, Expr, ExprKind, TextPiece};
use crate::mistake::Pos;
use crate::token::{Kind, Piece, Token};
use crate::words::{is_later_word, is_veer_word, not_ready};

/// What to say about a token that doesn't fit where it is, when there's something more
/// useful to say than the general mistake.
pub fn unexpected(t: &Token) -> Option<String> {
    Some(match &t.kind {
        Kind::Sign("=") => {
            "To compare, write `==`; to set a value, write `:`. A single `=` only defines a \
             state's options."
                .to_string()
        }
        Kind::Sign("[") => arrays_not_ready(),
        Kind::Sign("=>") => {
            "One-line blocks with `=>` aren't ready yet in this version of Veer.".to_string()
        }
        Kind::Sign("|") => "`|` splits the options of a one-line check, as in \
             `mood is? Calm: 1 | Angry: 2`. To join two questions, write `||`."
            .to_string(),
        Kind::Word(w) if is_later_word(w) => not_ready(w),
        _ => return None,
    })
}

fn arrays_not_ready() -> String {
    "Arrays and vectors, written with `[ ]`, aren't ready yet in this version of Veer.".to_string()
}

impl<'t> Parser<'t, '_> {
    /// A whole value. `either` can only start one, and a one-line check (`mood is? …`) can only
    /// follow one: after a sign, each needs brackets.
    pub(super) fn expr(&mut self) -> Option<Expr> {
        if self.at_word("either") {
            return self.either();
        }
        let value = self.fallback()?;
        if self.at_word("is") {
            if self.peek_at(1).is_some_and(|t| t.is_sign("?")) {
                return self.pick(value);
            }
            let is = self.peek()?;
            if is.pos.line == self.after_last().line {
                return self.fail(
                    is.pos,
                    "A question starts with `is`: `is mood == Mood.Calm? then { … }`. A one-line \
                     check is written with `is?` after the value: \
                     `mood is? Calm: \"relaxed\" | Angry: \"furious\"`.",
                );
            }
        }
        Some(value)
    }

    pub(super) fn either(&mut self) -> Option<Expr> {
        let pos = self.next()?.pos;
        let question = self.fallback()?;
        if !self.eat_sign("?") {
            let at = self.here();
            return self.fail(
                at,
                "`either` asks a question ending with `?`, then gives two values split by \
                 `or`: `either hp > 5? \"fine\" or \"hurt\"`.",
            );
        }
        let yes = self.expr()?;
        if !self.at_word("or") {
            let at = self.here();
            return self.fail(
                at,
                "`either` needs `or` between its two values: `either hp > 5? \"fine\" or \"hurt\"`.",
            );
        }
        self.at += 1;
        let no = self.expr()?;
        Some(Expr::new(
            ExprKind::Either {
                question: Box::new(question),
                yes: Box::new(yes),
                no: Box::new(no),
            },
            pos,
        ))
    }

    /// Signs that join two values, loosest first, each level reading the next one's values.
    fn joined(
        &mut self,
        signs: &[&'static str],
        next: fn(&mut Self) -> Option<Expr>,
    ) -> Option<Expr> {
        let mut left = next(self)?;
        while let Some(sign) = signs.iter().copied().find(|s| self.at_sign(s)) {
            self.at += 1;
            let right = next(self)?;
            let pos = left.pos;
            left = Expr::new(
                ExprKind::Binary {
                    sign,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                pos,
            );
        }
        Some(left)
    }

    pub(super) fn fallback(&mut self) -> Option<Expr> {
        self.joined(&["??"], Self::either_side)
    }

    fn either_side(&mut self) -> Option<Expr> {
        self.joined(&["||"], Self::both)
    }

    fn both(&mut self) -> Option<Expr> {
        self.joined(&["&&"], Self::not)
    }

    fn not(&mut self) -> Option<Expr> {
        if self.at_word("not") {
            let pos = self.next()?.pos;
            let value = self.not()?;
            return Some(Expr::new(
                ExprKind::Unary {
                    sign: "not",
                    value: Box::new(value),
                },
                pos,
            ));
        }
        self.compare()
    }

    fn compare(&mut self) -> Option<Expr> {
        const SIGNS: [&str; 6] = ["==", "!=", "<=", ">=", "<", ">"];
        let left = self.range()?;
        let pos = left.pos;
        let joined = if self.at_word("in") {
            self.at += 1;
            let range = self.range()?;
            Expr::new(
                ExprKind::In {
                    value: Box::new(left),
                    range: Box::new(range),
                },
                pos,
            )
        } else if let Some(sign) = SIGNS.iter().copied().find(|s| self.at_sign(s)) {
            self.at += 1;
            let right = self.range()?;
            Expr::new(
                ExprKind::Binary {
                    sign,
                    left: Box::new(left),
                    right: Box::new(right),
                },
                pos,
            )
        } else {
            return Some(left);
        };
        if let Some(t) = self
            .peek()
            .filter(|t| SIGNS.iter().any(|s| t.is_sign(s)) || t.is_word("in"))
        {
            return self.fail(
                t.pos,
                "Compare two values at a time, joined with `&&`: `0 < hp && hp < 10`.",
            );
        }
        Some(joined)
    }

    fn range(&mut self) -> Option<Expr> {
        let from = self.sum()?;
        if !self.eat_sign("..") {
            if self.at_word("by") {
                let at = self.here();
                return self.fail(at, "`by` sets the step of a range: `10..0 by -2`.");
            }
            return Some(from);
        }
        let to = self.sum()?;
        let by = if self.at_word("by") {
            self.at += 1;
            Some(Box::new(self.sum()?))
        } else {
            None
        };
        let pos = from.pos;
        Some(Expr::new(
            ExprKind::Range {
                from: Box::new(from),
                to: Box::new(to),
                by,
            },
            pos,
        ))
    }

    fn sum(&mut self) -> Option<Expr> {
        self.joined(&["+", "-"], Self::product)
    }

    fn product(&mut self) -> Option<Expr> {
        self.joined(&["*", "/", "%"], Self::negative)
    }

    fn negative(&mut self) -> Option<Expr> {
        if self.at_sign("-") {
            let pos = self.next()?.pos;
            let value = self.negative()?;
            return Some(Expr::new(
                ExprKind::Unary {
                    sign: "-",
                    value: Box::new(value),
                },
                pos,
            ));
        }
        self.tools()
    }

    /// A value followed by any number of tools: `name.trim().upper()`.
    fn tools(&mut self) -> Option<Expr> {
        let mut value = self.single()?;
        while self.at_sign(".") {
            self.at += 1;
            let Some(Token {
                kind: Kind::Word(name),
                pos,
                ..
            }) = self.peek()
            else {
                let at = self.here();
                return self.fail(
                    at,
                    "A tool's name is missing after `.`, as in `hp.round()`.",
                );
            };
            let pos = *pos;
            self.at += 1;
            if !self.at_sign("(") {
                // `GameState.ActiveGame`, or a field: the checker works out which.
                let start = value.pos;
                value = Expr::new(
                    ExprKind::Field {
                        of: Box::new(value),
                        name: name.clone(),
                        name_pos: pos,
                    },
                    start,
                );
                continue;
            }
            let args = self.arguments(name)?;
            let mut values = Vec::new();
            for arg in args {
                if let Some((arg_name, at)) = arg.name {
                    return self.fail(
                        at,
                        format!("`{name}` doesn't take named values: leave out `{arg_name}:`."),
                    );
                }
                values.push(arg.value);
            }
            let start = value.pos;
            value = Expr::new(
                ExprKind::Tool {
                    of: Box::new(value),
                    name: name.clone(),
                    args: values,
                },
                start,
            );
        }
        Some(value)
    }

    /// One value on its own: a number, text, a name, a call, or a value in brackets.
    fn single(&mut self) -> Option<Expr> {
        let Some(token) = self.peek() else {
            let at = self.after_last();
            return self.fail(at, self.value_missing());
        };
        let pos = token.pos;
        let kind = match &token.kind {
            Kind::Int(digits) => ExprKind::Int(digits.clone()),
            Kind::Float(f) => ExprKind::Float(*f),
            Kind::Text(t) => ExprKind::Text(t.clone()),
            Kind::Template(pieces) => {
                self.at += 1;
                return self.template(pieces, pos);
            }
            Kind::Word(w) => match w.as_str() {
                "true" => ExprKind::Bool(true),
                "false" => ExprKind::Bool(false),
                "nothing" => ExprKind::Nothing,
                "either" => {
                    return self.fail(
                        pos,
                        "After a sign, `either` goes in brackets: \
                         `\"You feel \" + (either hp > 5? \"fine\" or \"hurt\")`.",
                    );
                }
                w if is_later_word(w) => return self.fail(pos, not_ready(w)),
                w if is_veer_word(w) => {
                    let at = if token.pos.line == self.after_last().line || self.at == 0 {
                        pos
                    } else {
                        self.after_last()
                    };
                    let message = if w == "end" || w == "then" {
                        self.value_missing()
                    } else {
                        format!("`{w}` can't be used as a value.")
                    };
                    return self.fail(at, message);
                }
                name => {
                    self.at += 1;
                    if self.at_sign("(") {
                        let args = self.arguments(name)?;
                        return Some(Expr::new(
                            ExprKind::Call {
                                name: name.to_string(),
                                args,
                                written_order: Vec::new(),
                            },
                            pos,
                        ));
                    }
                    return Some(Expr::new(ExprKind::Name(name.to_string()), pos));
                }
            },
            Kind::Sign("(") => {
                let open = pos;
                self.at += 1;
                let inner = self.expr()?;
                if !self.eat_sign(")") {
                    let at = self.here();
                    let message = match self.peek() {
                        Some(t) if t.pos.line == at.line => unexpected(t),
                        _ => None,
                    };
                    return self.fail(
                        at,
                        message.unwrap_or_else(|| {
                            format!(
                                "The `(` on line {} isn't closed: it needs a `)`.",
                                open.line
                            )
                        }),
                    );
                }
                return Some(Expr::new(ExprKind::Brackets(Box::new(inner)), open));
            }
            Kind::Sign("{") => {
                return self.fail(
                    pos,
                    "Data blocks, written with `{ }`, aren't ready yet in this version of Veer.",
                );
            }
            Kind::Sign(s @ (";" | ")" | "," | "}" | "?")) => {
                let _ = s;
                let at = self.after_last();
                return self.fail(at, self.value_missing());
            }
            Kind::Sign(s) => {
                let message =
                    unexpected(token).unwrap_or_else(|| format!("A value can't start with `{s}`. Write a value here, like `1`, `\"text\"` or a name."));
                return self.fail(pos, message);
            }
        };
        self.at += 1;
        Some(Expr::new(kind, pos))
    }

    fn value_missing(&self) -> String {
        match self.at.checked_sub(1).and_then(|i| self.tokens.get(i)) {
            Some(t) => format!(
                "A value is missing after `{}`. Write one there, like `1`, `\"text\"` or a name.",
                t.shown()
            ),
            None => {
                "A value is missing here. Write one, like `1`, `\"text\"` or a name.".to_string()
            }
        }
    }

    /// Text with values in it: each value's tokens are read on their own.
    fn template(&mut self, pieces: &'t [Piece], pos: Pos) -> Option<Expr> {
        let mut parts = Vec::new();
        for piece in pieces {
            match piece {
                Piece::Text(t) => parts.push(TextPiece::Text(t.clone())),
                Piece::Value(tokens, open) => {
                    if tokens.is_empty() {
                        // Already pointed out by the lexer.
                        return None;
                    }
                    let mut inner = Parser {
                        tokens,
                        at: 0,
                        mistakes: &mut *self.mistakes,
                        resynced: false,
                    };
                    let value = inner.expr()?;
                    if let Some(t) = inner.peek() {
                        let message = unexpected(t).unwrap_or_else(|| {
                            "Only one value goes between `{` and `}` in text. Give each value its own \
                             braces: `\"{a} and {b}\"`."
                                .to_string()
                        });
                        let _ = open;
                        return self.fail(t.pos, message);
                    }
                    parts.push(TextPiece::Value(value));
                }
            }
        }
        Some(Expr::new(ExprKind::Template(parts), pos))
    }

    /// `( value, value, … )` after a method's or tool's name, with the `(` next. Values may be
    /// named: `(x: 3, y: 5)`.
    pub(super) fn arguments(&mut self, name: &str) -> Option<Vec<Arg>> {
        let open = self.next()?.pos;
        let mut args = Vec::new();
        if self.eat_sign(")") {
            return Some(args);
        }
        loop {
            let named = match (self.peek(), self.peek_at(1)) {
                (
                    Some(Token {
                        kind: Kind::Word(w),
                        pos,
                        ..
                    }),
                    Some(colon),
                ) if colon.is_sign(":") => {
                    self.at += 2;
                    Some((w.clone(), *pos))
                }
                _ => None,
            };
            if self.at_sign(")")
                || self.at_sign(";")
                || self.peek().is_none()
                || self.at_word("end")
            {
                // `print(;` or `print(` at a line's end.
                return self.fail(open, missing_bracket(name, open));
            }
            let value = self.expr()?;
            args.push(Arg { name: named, value });
            let token = self.peek();
            match token {
                Some(t) if t.is_sign(",") => {
                    self.at += 1;
                    if self.at_sign(")") {
                        self.at += 1;
                        return self.fail(
                            t.pos,
                            "There's a `,` with nothing after it. Take it out, or write the \
                             value that's missing after it.",
                        );
                    }
                }
                Some(t) if t.is_sign(")") => {
                    self.at += 1;
                    return Some(args);
                }
                Some(t) if t.pos.line == open.line && !t.is_sign(";") && !t.is_word("end") => {
                    let message = match &t.kind {
                        Kind::Text(_)
                        | Kind::Template(_)
                        | Kind::Int(_)
                        | Kind::Float(_)
                        | Kind::Word(_)
                            if !matches!(&t.kind, Kind::Word(w) if is_later_word(w)) =>
                        {
                            format!("Put a `,` between the values in {name}( … ).")
                        }
                        _ => unexpected(t).unwrap_or_else(|| missing_bracket(name, open)),
                    };
                    return self.fail(t.pos, message);
                }
                _ => {
                    // The bracket was never closed, but the statement ended: carry on from the
                    // next one.
                    self.mistakes.add(open, missing_bracket(name, open));
                    self.eat_sign(";");
                    self.resynced = true;
                    return None;
                }
            }
        }
    }
}

fn missing_bracket(name: &str, open: Pos) -> String {
    format!(
        "The `(` of {name}( on line {} isn't closed: it needs a `)`.",
        open.line
    )
}
