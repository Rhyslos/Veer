//! Checking statements, blocks and methods.

use std::collections::HashMap;

use super::{Checker, Found, Var};
use crate::ast::{Block, Declare, LoopKind, Method, Statement, Type};

impl Checker<'_> {
    /// Whether the statement being checked is at the top of the file, outside every block.
    fn at_top(&self) -> bool {
        self.scopes.is_empty() && self.method.is_none()
    }

    pub(super) fn statement(&mut self, statement: &mut Statement) {
        match statement {
            Statement::Print { values, .. } => {
                for value in values {
                    self.expr(value, None);
                    self.not_a_range(value);
                }
            }
            Statement::Declare(d) => self.declare(d, false),
            Statement::Set {
                pos,
                name,
                value,
                short,
            } => {
                let var = match self.find(name) {
                    Found::Var(var) => Some(var),
                    Found::TooEarly(var) => {
                        self.mistakes.add(*pos, too_early(name, var.pos.line));
                        None
                    }
                    Found::Method => {
                        self.mistakes.add(
                            *pos,
                            format!(
                                "`{name}` is a method, so it can't be given a value. To keep a \
                                 value, make a variable with another name: `int total: 0;`."
                            ),
                        );
                        None
                    }
                    Found::State => {
                        let example = self.first_option(name);
                        self.mistakes.add(
                            *pos,
                            format!(
                                "`{name}` is a state, so it can't be given a value. To keep one \
                                 of its options, make a variable: `{name} now: {example};`."
                            ),
                        );
                        None
                    }
                    Found::Unknown => {
                        let message = self.unknown_name(name, false);
                        self.mistakes.add(*pos, message);
                        None
                    }
                };
                let expect = var.as_ref().map(|v| v.ty.clone());
                self.expr(value, expect);
                let Some(var) = var else { return };
                if var.lock {
                    self.mistakes.add(
                        *pos,
                        format!(
                            "`{name}` is locked: it keeps the value it starts with. To change \
                             it, take `lock` off where it's made (line {}).",
                            var.pos.line
                        ),
                    );
                } else if var.counter {
                    self.mistakes.add(
                        *pos,
                        format!(
                            "`{name}` is set by the loop each round, so it can't be changed \
                             inside the loop. To work with a changed value, make a new \
                             variable from it: `{} next: {name};`.",
                            var.ty.word()
                        ),
                    );
                } else if short.is_some() && value.ty == Type::Float && var.ty == Type::Int {
                    self.mistakes.add(
                        *pos,
                        format!(
                            "`{name}` is an `int`, but this would make it a `float`. Round the \
                             value first: `.round()`, `.floor()` or `.ceil()`."
                        ),
                    );
                } else {
                    self.fit(&var.ty, value, &format!("`{name}`"));
                }
            }
            Statement::Call(e) => self.call_statement(e),
            Statement::Question {
                asks, otherwise, ..
            } => {
                for (question, block) in asks {
                    self.question(question);
                    self.block(block, &[]);
                }
                if let Some(block) = otherwise {
                    self.block(block, &[]);
                }
            }
            Statement::Loop { kind, body, .. } => self.repeat(kind, body),
            Statement::Check {
                pos,
                subject,
                whens,
            } => self.check_statement(*pos, subject, whens),
            Statement::State(d) => {
                if !self.at_top() {
                    self.mistakes.add(
                        d.pos,
                        format!(
                            "A state is made at the top of the file, not inside a block or \
                             method: move `state {} = [ … ];` out to the top.",
                            d.name
                        ),
                    );
                }
            }
            Statement::Stop(pos) => self.in_a_loop("stop", *pos),
            Statement::Skip(pos) => self.in_a_loop("skip", *pos),
            Statement::Return { pos, value } => {
                let Some((name, gives)) = self.method.clone() else {
                    self.mistakes.add(
                        *pos,
                        "`return` is only used inside a method, to give back its value and end \
                         it. To stop a loop, write `stop;`.",
                    );
                    if let Some(value) = value {
                        self.expr(value, None);
                    }
                    return;
                };
                match (gives, value) {
                    (None, Some(value)) => {
                        self.expr(value, None);
                        self.mistakes.add(
                            value.pos,
                            format!(
                                "`{name}` gives nothing back, so its `return` has no value: \
                                 write `return;`. To give back a value, write its type after \
                                 `method`: `method int {name}( … )`."
                            ),
                        );
                    }
                    (Some(ty), None) => {
                        self.mistakes.add(
                            *pos,
                            format!(
                                "`{name}` gives back {}, so `return` needs one: `return …;`.",
                                ty.plain()
                            ),
                        );
                    }
                    (Some(ty), Some(value)) => {
                        self.expr(value, Some(ty.clone()));
                        self.not_a_range(value);
                        self.fit(&ty, value, &format!("What `{name}` gives back"));
                    }
                    (None, None) => {}
                }
            }
            Statement::Method(m) => self.method(m),
        }
    }

    fn in_a_loop(&mut self, word: &str, pos: crate::mistake::Pos) {
        if self.loops == 0 {
            let fix = if word == "stop" && self.method.is_some() {
                " To leave a method, write `return;`."
            } else {
                ""
            };
            self.mistakes.add(
                pos,
                format!("`{word}` only works inside a loop, like `loop 3 {{ … {word}; … }}`.{fix}"),
            );
        }
    }

    fn declare(&mut self, d: &mut Declare, counter_loop: bool) {
        if !self.at_top() || counter_loop {
            // Top variables had their types looked at when they were gathered.
            self.known_type(&mut d.ty, d.ty_pos);
        }
        self.expr(&mut d.value, Some(d.ty.clone()));
        self.not_a_range(&d.value);
        self.fit(&d.ty, &mut d.value, &format!("`{}`", d.name));
        if self.at_top() && !counter_loop {
            // Gathered already; from here on, it can be used.
            self.made_at_top.insert(d.name.clone());
            return;
        }
        let maybe_nothing = !d.lock || d.value.maybe_nothing;
        self.make_var(
            &d.name,
            Var {
                ty: d.ty.clone(),
                pos: d.name_pos,
                lock: d.lock,
                maybe_nothing,
                counter: false,
            },
        );
    }

    /// A question asked by `is` or `loop ( … )`: it must say yes or no.
    fn question(&mut self, question: &mut crate::ast::Expr) {
        self.expr(question, None);
        self.not_a_range(question);
        if !matches!(question.ty, Type::Bool | Type::Unknown) {
            let shown = crate::ast::shown(question);
            let fix = match &question.ty {
                Type::State(state) => {
                    let example = self.first_option(state);
                    format!(" To ask about its option, compare it: `{shown} == {example}`.")
                }
                Type::Int | Type::Float | Type::BigInt => {
                    format!(" Compare it to make a question: `{shown} > 0`.")
                }
                Type::Text => format!(" Compare it to make a question: `{shown} == \"…\"`."),
                _ => String::new(),
            };
            self.mistakes.add(
                question.pos,
                format!(
                    "A question needs a yes or no (`true` or `false`), but `{shown}` is {}.{fix}",
                    question.ty.plain()
                ),
            );
        }
    }

    /// A block's statements, in a new scope holding `vars` (a loop's counter, say).
    pub(super) fn block(&mut self, block: &mut Block, vars: &[(String, Var)]) {
        self.scopes.push(HashMap::new());
        for (name, var) in vars {
            self.make_var(name, var.clone());
        }
        for statement in &mut block.statements {
            self.statement(statement);
        }
        self.scopes.pop();
    }

    fn repeat(&mut self, kind: &mut LoopKind, body: &mut Block) {
        let mut vars = Vec::new();
        // A counting loop's variable lives in a scope around the loop's own block.
        let mut outer_scope = false;
        match kind {
            LoopKind::Forever => {}
            LoopKind::Times(times) => {
                self.expr(times, None);
                self.not_a_range(times);
                if !matches!(times.ty, Type::Int | Type::Unknown) {
                    let shown = crate::ast::shown(times);
                    let message = if times.ty == Type::Bool {
                        format!(
                            "To repeat while a question says yes, put it in brackets: \
                             `loop ({shown}) {{ … }}`."
                        )
                    } else {
                        format!(
                            "`loop` repeats a whole number of times, but `{shown}` is {}.{}",
                            times.ty.plain(),
                            if times.ty == Type::Float {
                                format!(" Round it first: `loop ({shown}).round() {{ … }}`.")
                            } else {
                                " Give it an `int`, like `loop 3 { … }`.".to_string()
                            }
                        )
                    };
                    self.mistakes.add(times.pos, message);
                }
            }
            LoopKind::While(question) => {
                self.expr(question, None);
                if question.ty == Type::Int {
                    let shown = crate::ast::shown(question);
                    self.mistakes.add(
                        question.pos,
                        format!(
                            "`loop ( … )` repeats while a question says yes. To repeat a number \
                             of times, leave out the brackets: `loop {shown} {{ … }}`."
                        ),
                    );
                } else {
                    self.question(question);
                }
            }
            LoopKind::Count {
                start,
                keep_going,
                change,
            } => {
                self.scopes.push(HashMap::new());
                outer_scope = true;
                self.declare(start, true);
                self.question(keep_going);
                self.statement(change);
            }
            LoopKind::In {
                ty,
                ty_pos,
                name,
                name_pos,
                over,
            } => {
                self.known_type(ty, *ty_pos);
                let holds = self.loop_over(ty, *ty_pos, name, over);
                vars.push((
                    name.clone(),
                    Var {
                        ty: holds,
                        pos: *name_pos,
                        lock: false,
                        maybe_nothing: false,
                        counter: true,
                    },
                ));
            }
        }
        self.loops += 1;
        self.block(body, &vars);
        self.loops -= 1;
        if outer_scope {
            self.scopes.pop();
        }
    }

    fn method(&mut self, m: &mut Method) {
        if !self.at_top() {
            self.mistakes.add(
                m.pos,
                format!(
                    "A method is written at the top of the file, not inside a block or another \
                     method: move `method {}( … ) {{ … }}` out to the top.",
                    m.name
                ),
            );
            return;
        }
        // Defaults were checked when the method was gathered.
        let params: Vec<(String, Var)> = m
            .params
            .iter()
            .map(|p| {
                (
                    p.name.clone(),
                    Var {
                        ty: p.ty.clone(),
                        pos: p.pos,
                        lock: false,
                        maybe_nothing: true,
                        counter: false,
                    },
                )
            })
            .collect();
        self.method = Some((m.name.clone(), m.gives.as_ref().map(|(ty, _)| ty.clone())));
        let loops = std::mem::take(&mut self.loops);
        self.block(&mut m.body, &params);
        self.loops = loops;
        self.method = None;
        if let Some((ty, _)) = &m.gives {
            if !always_returns(&m.body.statements) {
                self.mistakes.add(
                    m.pos,
                    format!(
                        "`{}` gives back {}, but can reach its end without giving one: every way \
                         through it needs a `return …;`.",
                        m.name,
                        ty.plain()
                    ),
                );
            }
        }
    }
}

/// Whether statements always end in `return` (or never end at all): then a method can't reach
/// its end without giving back its value.
fn always_returns(statements: &[Statement]) -> bool {
    statements.iter().any(|s| match s {
        Statement::Return { .. } => true,
        Statement::Question {
            asks,
            otherwise: Some(last),
            ..
        } => {
            asks.iter().all(|(_, b)| always_returns(&b.statements))
                && always_returns(&last.statements)
        }
        Statement::Loop {
            kind: LoopKind::Forever,
            body,
            ..
        } => !stops(&body.statements),
        // A `check` covers every option, so one of its `when`s always runs.
        Statement::Check { whens, .. } => {
            !whens.is_empty() && whens.iter().all(|w| always_returns(&w.body.statements))
        }
        _ => false,
    })
}

/// Whether a loop's own statements have a `stop` for it (not one belonging to a loop inside).
fn stops(statements: &[Statement]) -> bool {
    statements.iter().any(|s| match s {
        Statement::Stop(_) => true,
        Statement::Question {
            asks, otherwise, ..
        } => {
            asks.iter().any(|(_, b)| stops(&b.statements))
                || otherwise.as_ref().is_some_and(|b| stops(&b.statements))
        }
        Statement::Check { whens, .. } => whens.iter().any(|w| stops(&w.body.statements)),
        _ => false,
    })
}

pub(super) fn too_early(name: &str, line: usize) -> String {
    format!(
        "`{name}` is used here before it's made, on line {line}. Move the line that makes it \
         above the line that uses it."
    )
}
