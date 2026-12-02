//! States: `state Mood = [Calm, Angry];`, `check mood { when Calm { … } }`, and the one-line
//! check `mood is? Calm: "relaxed" | Angry: "furious"`.

use super::Parser;
use crate::ast::{Branch, Expr, ExprKind, OptionDef, StateDef, Statement, When};
use crate::mistake::Pos;
use crate::token::{Kind, Token};
use crate::words::is_veer_word;

impl<'t> Parser<'t, '_> {
    /// `state GameState = [MainMenu, ActiveGame [Exploration, Combat]];`
    pub(super) fn state(&mut self, pos: Pos) -> Option<Statement> {
        // `state: …` (a module's own state) was read as a change before coming here.
        self.at += 1;
        let (name, name_pos) = self.new_name("state")?;
        match self.peek() {
            Some(t) if t.is_sign("=") => self.at += 1,
            Some(t) if t.is_sign(":") => {
                return self.fail(
                    t.pos,
                    format!(
                        "A state's options are given with `=`, the one place Veer uses it: \
                         `state {name} = [ … ];`."
                    ),
                );
            }
            Some(t) if t.is_sign("[") => {
                return self.fail(
                    t.pos,
                    format!("Write `=` before a state's options: `state {name} = [ … ];`."),
                );
            }
            _ => {
                let at = self.here();
                return self.fail(
                    at,
                    format!("A state is a list of options: `state {name} = [Calm, Angry];`."),
                );
            }
        }
        let options = self.options(&name)?;
        self.semicolon()?;
        Some(Statement::State(StateDef {
            pos,
            name,
            name_pos,
            options,
        }))
    }

    /// `[A, B [C, D]]`, with the `[` next. `outer` names what the options are in, for mistakes.
    fn options(&mut self, outer: &str) -> Option<Vec<OptionDef>> {
        self.nested(|parser| parser.options_inside(outer))
    }

    fn options_inside(&mut self, outer: &str) -> Option<Vec<OptionDef>> {
        let Some(open) = self.peek().filter(|t| t.is_sign("[")).map(|t| t.pos) else {
            let at = self.here();
            return self.fail(
                at,
                "A state's options go in `[ ]`, split by `,`: `state Mood = [Calm, Angry];`.",
            );
        };
        self.at += 1;
        let mut options = Vec::new();
        loop {
            if self.eat_sign("]") {
                if options.is_empty() {
                    let message = format!(
                        "`{outer}` has no options in its `[ ]`. Write at least one, like \
                         `[Calm, Angry]`, or leave out the `[ ]` for an option with none inside."
                    );
                    return self.fail(open, message);
                }
                return Some(options);
            }
            let (name, pos) = match self.peek() {
                Some(Token {
                    kind: Kind::Word(w),
                    pos,
                    ..
                }) if !is_veer_word(w) => (w.clone(), *pos),
                Some(Token {
                    kind: Kind::Word(w),
                    pos,
                    ..
                }) => {
                    return self.fail(
                        *pos,
                        format!(
                            "`{w}` is one of Veer's own words, so it can't be an option's name. \
                             Give the option another name."
                        ),
                    );
                }
                Some(t) if t.pos.line == open.line || t.pos.line == self.after_last().line => {
                    let message = if t.is_sign(";") || t.is_word("end") {
                        format!(
                            "The `[` on line {} isn't closed: it needs a `]` after the last \
                             option.",
                            open.line
                        )
                    } else {
                        format!(
                            "An option's name goes here: a state's options are names split by \
                             `,`, like `[Calm, Angry]`. `{}` isn't a name.",
                            t.shown()
                        )
                    };
                    return self.fail(t.pos, message);
                }
                _ => {
                    let at = self.here();
                    return self.fail(
                        at,
                        format!(
                            "The `[` on line {} isn't closed: it needs a `]` after the last option.",
                            open.line
                        ),
                    );
                }
            };
            self.at += 1;
            let inner = if self.at_sign("[") {
                self.options(&name)?
            } else {
                Vec::new()
            };
            options.push(OptionDef { name, pos, inner });
            if self.eat_sign(",") || self.at_sign("]") {
                continue;
            }
            let at = self.here();
            let message = match self.peek() {
                Some(t) if t.pos.line == at.line && matches!(t.kind, Kind::Word(_)) => {
                    "Put a `,` between a state's options: `[Calm, Angry]`.".to_string()
                }
                _ => format!(
                    "The `[` on line {} isn't closed: it needs a `]` after the last option.",
                    open.line
                ),
            };
            return self.fail(at, message);
        }
    }

    /// An option's path, next: `Calm`, or `ActiveGame.Combat` for one inside another.
    pub(super) fn option_path(&mut self, missing: &str) -> Option<(Vec<String>, Pos)> {
        let Some(Token {
            kind: Kind::Word(first),
            pos,
            ..
        }) = self.peek()
        else {
            let at = self.here();
            return self.fail(at, missing);
        };
        if is_veer_word(first) {
            return self.fail(*pos, missing);
        }
        let pos = *pos;
        let mut path = vec![first.clone()];
        self.at += 1;
        while self.at_sign(".") {
            self.at += 1;
            match self.peek() {
                Some(Token {
                    kind: Kind::Word(w),
                    ..
                }) if !is_veer_word(w) => {
                    path.push(w.clone());
                    self.at += 1;
                }
                _ => {
                    let at = self.here();
                    return self.fail(
                        at,
                        "An option's name is missing after `.`, as in `ActiveGame.Combat`.",
                    );
                }
            }
        }
        Some((path, pos))
    }

    /// `check mood { when Calm { … } when Angry { … } }`
    pub(super) fn check(&mut self, pos: Pos) -> Option<Statement> {
        self.at += 1;
        let subject = self.expr()?;
        let Some(open) = self.peek().filter(|t| t.is_sign("{")).map(|t| t.pos) else {
            let at = self.here();
            return self.fail(
                at,
                "`check` is followed by a block with a `when` for each option: \
                 `check mood { when Calm { … } when Angry { … } }`.",
            );
        };
        self.at += 1;
        let mut whens = Vec::new();
        loop {
            match self.peek() {
                None => {
                    self.unclosed(open, Vec::new());
                    break;
                }
                Some(t) if t.is_word("end") => {
                    self.unclosed(open, Vec::new());
                    break;
                }
                Some(_) if self.at_free_semicolon() => self.at += 1,
                Some(t) if t.is_sign("}") => {
                    self.at += 1;
                    break;
                }
                Some(t) if t.is_word("when") => {
                    if let Some(when) = self.when() {
                        whens.push(when);
                    } else {
                        whens.push(When::broken(t.pos));
                        self.skip_to_next_when();
                    }
                }
                Some(t) => {
                    let message = if t.is_word("or") {
                        "A `check` has no `or`: every option gets its own `when`, like \
                         `when Angry { … }`."
                    } else {
                        "Inside a `check`, each part starts with `when` and one of the state's \
                         options: `when Calm { … }`."
                    };
                    self.mistakes.add(t.pos, message);
                    whens.push(When::broken(t.pos));
                    self.at += 1;
                    self.skip_to_next_when();
                }
            }
        }
        Some(Statement::Check {
            pos,
            subject,
            whens,
        })
    }

    /// `when ActiveGame.Combat { … }`, with `when` next.
    fn when(&mut self) -> Option<When> {
        let pos = self.next()?.pos;
        let (path, path_pos) = self.option_path(
            "`when` names one of the state's options, then its block: `when Calm { … }`.",
        )?;
        let mut also = Vec::new();
        while self.eat_sign(",") {
            also.push(self.option_path(
                "After a `,`, a `when` names another of the state's options: \
                 `when Calm, Busy { … }`.",
            )?);
        }
        let shown = path.join(".");
        let body = self.block(&format!(
            "A `when`'s code goes in braces: `when {shown} {{ … }}`."
        ))?;
        Some(When {
            pos,
            path,
            path_pos,
            also,
            body,
            covers: Vec::new(),
        })
    }

    /// After a mistake inside a `check`: skips to its next `when`, or to its closing `}`.
    fn skip_to_next_when(&mut self) {
        let mut depth = 0usize;
        while let Some(t) = self.peek() {
            if t.is_word("end") || (depth == 0 && (t.is_word("when") || t.is_sign("}"))) {
                return;
            }
            if t.is_sign("{") {
                depth += 1;
            } else if t.is_sign("}") {
                depth -= 1;
            }
            self.at += 1;
        }
    }

    /// The one-line check after its subject, with `is?` next:
    /// `mood is? Calm: "relaxed" | Angry: "furious"`.
    pub(super) fn pick(&mut self, subject: Expr) -> Option<Expr> {
        let pos = subject.pos;
        self.at += 2;
        let mut branches = Vec::new();
        loop {
            let (path, at) = self.option_path(
                "A one-line check names each option, then `:` and its value: \
                 `mood is? Calm: \"relaxed\" | Angry: \"furious\"`.",
            )?;
            let mut also = Vec::new();
            while self.eat_sign(",") {
                also.push(self.option_path(
                    "After a `,`, a one-line check names another option: \
                     `mood is? Calm, Busy: \"fine\" | Angry: \"furious\"`.",
                )?);
            }
            match self.peek() {
                Some(t) if t.is_sign(":") => self.at += 1,
                _ => {
                    let here = self.here();
                    let shown = path.join(".");
                    return self.fail(
                        here,
                        format!(
                            "In a one-line check, each option is followed by `:` and its value: \
                             `{shown}: \"…\"`."
                        ),
                    );
                }
            }
            let value = if self.at_word("either") {
                self.either()?
            } else {
                self.fallback()?
            };
            if let Some(t) = self.peek().filter(|t| t.is_sign(":")) {
                return self.fail(
                    t.pos,
                    "In a one-line check, options are split by one `|`: \
                     `mood is? Calm: \"relaxed\" | Busy: \"busy\"`.",
                );
            }
            if self.at_word("is") && self.peek_at(1).is_some_and(|t| t.is_sign("?")) {
                let here = self.here();
                return self.fail(
                    here,
                    "A one-line check inside another goes in brackets: \
                     `Calm: (pet is? Cat: 1 | Dog: 2)`.",
                );
            }
            branches.push(Branch {
                path,
                pos: at,
                also,
                value,
                covers: Vec::new(),
            });
            if !self.eat_sign("|") {
                break;
            }
        }
        Some(Expr::new(
            ExprKind::Pick {
                subject: Box::new(subject),
                branches,
            },
            pos,
        ))
    }
}
