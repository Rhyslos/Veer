//! Checking a `check` on a value (`check lives { when 0 => …; when 3..9 => …; or => …; }`) and
//! a `check` with questions (`check { when hp <= 0 => …; or => …; }`), as statements and as
//! values (decision 174). A state's `check` is in `states.rs`.

use super::values::to_big;
use super::Checker;
use crate::ast::{shown, Block, Case, Expr, ExprKind, Type};
use crate::mistake::Pos;

/// What one `when`'s fixed values answer to, for finding overlaps.
#[derive(Clone, PartialEq)]
enum Answers {
    Whole(i64, i64),
    Text(String),
    Bool(bool),
}

impl Answers {
    fn overlaps(&self, other: &Answers) -> bool {
        match (self, other) {
            (Answers::Whole(a, b), Answers::Whole(c, d)) => a <= d && c <= b,
            _ => self == other,
        }
    }
}

impl Checker<'_> {
    /// A `check` on a value or with questions, as a statement.
    pub(super) fn choose_statement(
        &mut self,
        pos: Pos,
        subject: &mut Option<Expr>,
        cases: &mut [Case<Block>],
        or: &mut Option<(Pos, Block)>,
    ) {
        self.choose_tests(
            pos,
            subject.as_mut(),
            cases,
            or.as_ref().map(|o| o.0),
            false,
        );
        for case in cases.iter_mut() {
            self.block(&mut case.then, &[]);
        }
        if let Some((_, block)) = or {
            self.block(block, &[]);
        }
    }

    /// A `check` giving a value: the type its answers have together, and whether it might be
    /// `nothing`.
    pub(super) fn choose_value(&mut self, e: &mut Expr, expect: Option<Type>) -> (Type, bool) {
        let pos = e.pos;
        let ExprKind::Choose { subject, cases, or } = &mut e.kind else {
            unreachable!("choose_value() is only given checks");
        };
        let or_pos = or.as_ref().map(|o| o.0);
        self.choose_tests(pos, subject.as_deref_mut(), cases, or_pos, true);
        let mut ty = expect;
        let mut answers: Vec<(String, &mut Expr)> = cases
            .iter_mut()
            .map(|c| {
                let head = match c.tests.first() {
                    Some(t) => format!("when {}", shown(t)),
                    None => "when …".to_string(),
                };
                (head, &mut c.then)
            })
            .collect();
        if let Some((_, value)) = or {
            answers.push(("or".to_string(), &mut **value));
        }
        for (_, value) in answers.iter_mut() {
            self.expr(value, ty.clone());
            self.not_a_range(value);
            if ty.is_none() && value.ty != Type::Nothing {
                ty = Some(value.ty.clone());
            }
        }
        let maybe_nothing = answers.iter().any(|(_, v)| v.maybe_nothing);
        let mut together = Type::Nothing;
        for i in 0..answers.len() {
            match self.joined(&together, &answers[i].1.ty) {
                Some(t) => together = t,
                None => {
                    let first = answers
                        .iter()
                        .find(|(_, v)| v.ty != Type::Nothing)
                        .map_or_else(String::new, |(h, _)| h.clone());
                    let (head, value) = &answers[i];
                    self.mistakes.add(
                        value.pos,
                        format!(
                            "A `check` gives values of one type, but `{}` (for `{head}`) is {} \
                             and the value for `{first}` is {}. Make them the same type.",
                            shown(value),
                            value.ty.plain(),
                            together.plain()
                        ),
                    );
                    return (Type::Unknown, maybe_nothing);
                }
            }
        }
        if together == Type::BigInt {
            for (_, value) in answers.iter_mut() {
                if value.ty == Type::Int {
                    to_big(value);
                }
            }
        }
        (together, maybe_nothing)
    }

    /// The value checked and what each `when` answers to: fixed values that don't overlap for
    /// a value, or a question each; and an `or` where one is needed.
    fn choose_tests<T>(
        &mut self,
        pos: Pos,
        subject: Option<&mut Expr>,
        cases: &mut [Case<T>],
        or: Option<Pos>,
        as_value: bool,
    ) {
        let broken = cases.iter().any(|c| c.tests.is_empty());
        let Some(subject) = subject else {
            self.questions(pos, cases, or, broken, as_value);
            return;
        };
        self.expr(subject, None);
        self.not_a_range(subject);
        let s = shown(subject);
        match subject.ty.clone() {
            Type::Int | Type::Text | Type::Bool => {}
            Type::Unknown => return,
            Type::State(state) => {
                let example = if as_value {
                    format!(
                        "For a value for each option, write a one-line check: `{s} is? Calm: … | \
                         Angry: …`."
                    )
                } else if or.is_some() {
                    format!(
                        "A `check` on a state has no `or`: every option gets its own `when`, so \
                         a new option of `{state}` is pointed out wherever it needs one. Take \
                         the `or` out and give each option left a `when`."
                    )
                } else {
                    "Name them as they're written in the state: `when Calm { … }`.".to_string()
                };
                let what = if as_value || or.is_some() {
                    ""
                } else {
                    ", so each `when` names one of its options"
                };
                self.mistakes.add(
                    or.filter(|_| !as_value).unwrap_or(pos),
                    format!("`{s}` is {}{what}. {example}", subject.ty.plain()),
                );
                return;
            }
            Type::Float => {
                self.mistakes.add(
                    pos,
                    format!(
                        "`{s}` is a `float`, and a `check` on a value takes a whole number, text \
                         or `true` or `false`: numbers with a fraction are seldom exactly one \
                         value. Ask questions instead: `check {{ when {s} < 1.0 => …; or => …; \
                         }}`."
                    ),
                );
                return;
            }
            other => {
                self.mistakes.add(
                    pos,
                    format!(
                        "A `check` on a value takes a whole number, text or `true` or `false`, \
                         and `{s}` is {}. Ask questions instead: `check {{ when … => …; or => \
                         …; }}`.",
                        other.plain()
                    ),
                );
                return;
            }
        }
        let ty = subject.ty.clone();
        let mut seen: Vec<(Answers, String, Pos)> = Vec::new();
        for case in cases.iter_mut() {
            for test in case.tests.iter_mut() {
                let Some(answers) = self.fixed_answer(&s, &ty, test) else {
                    continue;
                };
                if let Some((_, written, at)) = seen.iter().find(|(a, _, _)| a.overlaps(&answers)) {
                    let message = format!(
                        "`{}` is answered already by the `when` on line {} (`{written}`): each \
                         value runs one `when`, so it's answered once. Take it out of one of them.",
                        shown(test),
                        at.line
                    );
                    self.mistakes.add(test.pos, message);
                    continue;
                }
                seen.push((answers, shown(test), test.pos));
            }
        }
        let both = ty == Type::Bool
            && [true, false]
                .iter()
                .all(|b| seen.iter().any(|(a, _, _)| *a == Answers::Bool(*b)));
        match or {
            Some(at) if both => self.mistakes.add(
                at,
                "This `or` never runs: `true` and `false` each have a `when`. Take it out.",
            ),
            None if !both && !broken => {
                if cases.is_empty() {
                    self.mistakes.add(
                        pos,
                        format!(
                            "This `check` has no `when`: give it one for each value that does \
                             something, like `when 0 => …`, and an `or => …` for the rest. With \
                             nothing to tell apart, `check {s}` isn't needed."
                        ),
                    );
                    return;
                }
                let what = if ty == Type::Bool {
                    "`true` and `false` each need a `when`, or an `or => …` for the one left out"
                } else {
                    "a `check` on a value needs an `or => …` last, for every value its `when`s \
                     don't answer"
                };
                let fix = if as_value {
                    "Add one before the `}`, like `or => 0;`."
                } else {
                    "Add one before the `}`, like `or => { }` when nothing needs doing."
                };
                self.mistakes
                    .add(pos, format!("`check {s}` has no `or`: {what}. {fix}"));
            }
            _ => {}
        }
    }

    /// A `when`'s value in a `check` on a value of type `ty` (written `s`): written out, of
    /// that type, or a range of whole numbers. What it answers to, or `None` after a mistake.
    fn fixed_answer(&mut self, s: &str, ty: &Type, test: &mut Expr) -> Option<Answers> {
        let t = shown(test);
        let worked_out = |checker: &mut Self, test: &Expr| {
            checker.mistakes.add(
                test.pos,
                format!(
                    "Each `when` in `check {s}` takes values written out (a number, text, `true` \
                     or `false`, or a range like `3..9`), and `{t}` is worked out while running. \
                     To ask about it, ask questions: `check {{ when {s} == {t} => …; or => …; }}`."
                ),
            );
        };
        let written = match &test.kind {
            ExprKind::Int(_) | ExprKind::Unary { sign: "-", .. } => {
                whole(test).map(|n| (Type::Int, Answers::Whole(n, n)))
            }
            ExprKind::Text(text) => Some((Type::Text, Answers::Text(text.clone()))),
            ExprKind::Bool(b) => Some((Type::Bool, Answers::Bool(*b))),
            ExprKind::Float(_) => Some((Type::Float, Answers::Bool(false))),
            ExprKind::Range { from, to, by } => {
                let end = whole;
                if let Some(by) = by {
                    self.mistakes.add(
                        by.pos,
                        format!(
                            "A `when`'s range answers to every whole number from one end to the \
                             other, so it takes no step: write `{}..{}`.",
                            shown(from),
                            shown(to)
                        ),
                    );
                    return None;
                }
                match (end(from), end(to)) {
                    (Some(low), Some(high)) if low > high => {
                        self.mistakes.add(
                            test.pos,
                            format!(
                                "A `when`'s range is written from its smaller end: \
                                 `{high}..{low}`."
                            ),
                        );
                        return None;
                    }
                    (Some(low), Some(high)) => Some((Type::Int, Answers::Whole(low, high))),
                    _ => {
                        worked_out(self, test);
                        return None;
                    }
                }
            }
            _ => None,
        };
        let Some((written_ty, answers)) = written else {
            worked_out(self, test);
            return None;
        };
        if written_ty != *ty {
            let what = match written_ty {
                Type::Int if matches!(test.kind, ExprKind::Range { .. }) => {
                    "a range of whole numbers".to_string()
                }
                other => other.plain(),
            };
            let example = match ty {
                Type::Int => "`when 0 => …`",
                Type::Text => "`when \"sword\" => …`",
                _ => "`when true => …`",
            };
            let answers = match ty {
                Type::Int => "whole numbers",
                Type::Text => "text",
                _ => "`true` or `false`",
            };
            self.mistakes.add(
                test.pos,
                format!(
                    "`{s}` is {}, so each `when` answers to {answers}, and `{t}` is {what}: \
                     {example}.",
                    ty.plain()
                ),
            );
            return None;
        }
        if !matches!(test.kind, ExprKind::Range { .. }) {
            self.expr(test, Some(ty.clone()));
        }
        Some(answers)
    }

    /// A `check` with questions: each `when` a yes or no, the first yes running, and an `or`.
    fn questions<T>(
        &mut self,
        pos: Pos,
        cases: &mut [Case<T>],
        or: Option<Pos>,
        broken: bool,
        as_value: bool,
    ) {
        if cases.is_empty() && !broken {
            self.mistakes.add(
                pos,
                "This `check` has nothing after it and no questions in it. Give it the value it \
                 checks, `check lives { when 0 => …; or => …; }`, or questions, \
                 `check { when hp <= 0 => …; or => …; }`.",
            );
            return;
        }
        for case in cases.iter_mut() {
            let Some(question) = case.tests.first_mut() else {
                continue;
            };
            self.expr(question, Some(Type::Bool));
            self.not_a_range(question);
            if !matches!(question.ty, Type::Bool | Type::Unknown) {
                let q = shown(question);
                self.mistakes.add(
                    question.pos,
                    format!(
                        "Each `when` in a `check` with questions asks a question, a yes or no, \
                         and `{q}` is {}. Ask something about it, like `when {q} == … => …`, or \
                         check its value: `check {q} {{ when … => …; or => …; }}`.",
                        question.ty.plain()
                    ),
                );
            }
        }
        if or.is_none() && !broken {
            let fix = if as_value {
                "`or => Mood.Calm;`"
            } else {
                "`or => { }` when nothing needs doing"
            };
            self.mistakes.add(
                pos,
                format!(
                    "A `check` with questions needs an `or => …` last, for when no question says \
                     yes. Add one before the `}}`, like {fix}."
                ),
            );
        }
    }
}

/// A whole number written out, with a `-` in front or not.
fn whole(e: &Expr) -> Option<i64> {
    match &e.kind {
        ExprKind::Int(n) => n.parse().ok(),
        ExprKind::Unary { sign: "-", value } => whole(value).map(|n: i64| -n),
        _ => None,
    }
}
