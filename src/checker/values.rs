//! Checking values: their types, whether they might be `nothing`, and calls to methods.

use super::statements::too_early;
use super::{Checker, Found, INT_MAX};
use crate::ast::{shown, Arg, Expr, ExprKind, TextPiece, Type};

impl Checker<'_> {
    /// Works out a value's type, pointing out mistakes inside it. `expect` is the type wanted
    /// where the value goes, so a long whole number can be a `bigInt` there.
    pub(super) fn expr(&mut self, e: &mut Expr, expect: Option<Type>) {
        let (ty, maybe_nothing) = self.kind(e, expect);
        e.ty = ty;
        e.maybe_nothing = maybe_nothing;
    }

    fn kind(&mut self, e: &mut Expr, expect: Option<Type>) -> (Type, bool) {
        let pos = e.pos;
        match &mut e.kind {
            ExprKind::Int(digits) => {
                let fits = digits.parse::<u64>().is_ok_and(|n| n <= INT_MAX);
                if fits {
                    (Type::Int, false)
                } else if expect == Some(Type::BigInt) {
                    (Type::BigInt, false)
                } else {
                    self.mistakes.add(
                        pos,
                        "This whole number is too big for an `int`, which holds whole numbers up \
                         to 9,007,199,254,740,991, and down to minus that. For bigger ones, use \
                         a `bigInt`.",
                    );
                    (Type::Unknown, false)
                }
            }
            ExprKind::Float(f) => {
                if f.is_infinite() {
                    self.mistakes
                        .add(pos, "This number is too big for a `float`.");
                }
                (Type::Float, false)
            }
            ExprKind::Text(_) => (Type::Text, false),
            ExprKind::Template(pieces) => {
                for piece in pieces {
                    if let TextPiece::Value(value) = piece {
                        self.expr(value, None);
                        self.not_a_range(value);
                    }
                }
                (Type::Text, false)
            }
            ExprKind::Bool(_) => (Type::Bool, false),
            ExprKind::Nothing => (Type::Nothing, true),
            ExprKind::Name(name) => match self.find(name) {
                Found::Var(var) => (var.ty, var.maybe_nothing),
                Found::TooEarly(var) => {
                    self.mistakes.add(pos, too_early(name, var.pos.line));
                    (Type::Unknown, true)
                }
                Found::Method => {
                    self.mistakes.add(
                        pos,
                        format!("`{name}` is a method: call it with brackets, as in `{name}()`."),
                    );
                    (Type::Unknown, true)
                }
                Found::Unknown => {
                    let message = self.unknown_name(name, false);
                    self.mistakes.add(pos, message);
                    (Type::Unknown, true)
                }
            },
            ExprKind::Call { .. } => self.call(e, true),
            ExprKind::Tool { .. } => self.tool(e),
            ExprKind::Unary { sign, value } => {
                let sign = *sign;
                self.expr(value, expect);
                if sign == "not" {
                    self.wants(value, Type::Bool, "`not` turns round a yes or no");
                    (Type::Bool, false)
                } else {
                    if !value.ty.is_number() && value.ty != Type::Unknown {
                        self.not_maths("-", value);
                        return (Type::Unknown, false);
                    }
                    (value.ty, false)
                }
            }
            ExprKind::Brackets(inner) => {
                self.expr(inner, expect);
                (inner.ty, inner.maybe_nothing)
            }
            ExprKind::Binary { .. } => self.binary(e, expect),
            ExprKind::Either { question, yes, no } => {
                self.expr(question, None);
                self.wants(
                    question,
                    Type::Bool,
                    "`either` asks a question with a yes or no",
                );
                self.expr(yes, expect);
                self.expr(no, expect.or(Some(yes.ty)));
                self.not_a_range(yes);
                self.not_a_range(no);
                let maybe_nothing = yes.maybe_nothing || no.maybe_nothing;
                match unify(yes, no) {
                    Some(ty) => (ty, maybe_nothing),
                    None => {
                        self.mistakes.add(
                            no.pos,
                            format!(
                                "`either` picks one of two values of the same type, but `{}` is \
                                 {} and `{}` is {}.",
                                shown(yes),
                                yes.ty.plain(),
                                shown(no),
                                no.ty.plain()
                            ),
                        );
                        (Type::Unknown, maybe_nothing)
                    }
                }
            }
            ExprKind::Range { .. } => {
                self.range(e);
                (Type::Range, false)
            }
            ExprKind::In { value, range } => {
                self.expr(value, None);
                if matches!(range.kind, ExprKind::Range { .. }) {
                    self.range(range);
                } else {
                    self.mistakes.add(
                        range.pos,
                        "This version of Veer can ask `in` about a range, like `1..5`. Asking \
                         about a state's options or an array isn't ready yet.",
                    );
                    return (Type::Bool, false);
                }
                match value.ty {
                    Type::Int | Type::Unknown => {}
                    Type::Float => {
                        let v = shown(value);
                        self.mistakes.add(
                            value.pos,
                            format!(
                                "A range holds whole numbers, and `{v}` is a `float`. Round it \
                                 first (`{v}.round() in …`), or compare: `{v} >= 1 && {v} <= 5`."
                            ),
                        );
                    }
                    other => {
                        self.mistakes.add(
                            value.pos,
                            format!(
                                "A range holds whole numbers, and `{}` is {}.",
                                shown(value),
                                other.plain()
                            ),
                        );
                    }
                }
                (Type::Bool, false)
            }
            ExprKind::ToBig(inner) => (Type::BigInt, inner.maybe_nothing),
        }
    }

    /// `1..6 by 2`: whole numbers, and a step that isn't 0.
    pub(super) fn range(&mut self, e: &mut Expr) {
        e.ty = Type::Range;
        let ExprKind::Range { from, to, by } = &mut e.kind else {
            return;
        };
        for part in [Some(from), Some(to), by.as_mut()].into_iter().flatten() {
            self.expr(part, None);
            if !matches!(part.ty, Type::Int | Type::Unknown) {
                self.mistakes.add(
                    part.pos,
                    format!(
                        "A range counts with whole numbers (`int`s), but `{}` is {}.",
                        shown(part),
                        part.ty.plain()
                    ),
                );
            }
        }
        if let Some(by) = by {
            if is_zero(by) {
                self.mistakes.add(
                    by.pos,
                    "A range's step can't be 0: it would never get anywhere.",
                );
            }
        }
    }

    /// A range anywhere but a loop or after `in` is a mistake.
    pub(super) fn not_a_range(&mut self, e: &Expr) {
        if e.ty == Type::Range {
            self.mistakes.add(
                e.pos,
                "A range like `1..6` only goes in a loop (`loop (int i in 1..6)`) or after `in` \
                 (`is hp in 1..5?`).",
            );
        }
    }

    /// Points out a value that isn't of type `want`. `job` says why it's wanted.
    fn wants(&mut self, e: &Expr, want: Type, job: &str) {
        if e.ty != want && e.ty != Type::Unknown {
            self.mistakes.add(
                e.pos,
                format!("{job}, but `{}` is {}.", shown(e), e.ty.plain()),
            );
        }
    }

    fn not_maths(&mut self, sign: &str, e: &Expr) {
        let message = if e.ty == Type::Nothing {
            format!("`nothing` can't be used with `{sign}`: it means no value at all.")
        } else if sign == "+" {
            format!(
                "`+` adds numbers or joins text, and `{}` is {}.",
                shown(e),
                e.ty.plain()
            )
        } else {
            format!(
                "`{sign}` works on numbers, and `{}` is {}.",
                shown(e),
                e.ty.plain()
            )
        };
        self.mistakes.add(e.pos, message);
    }

    fn binary(&mut self, e: &mut Expr, expect: Option<Type>) -> (Type, bool) {
        let ExprKind::Binary { sign, left, right } = &mut e.kind else {
            unreachable!("binary() is only given two values joined by a sign");
        };
        let sign = *sign;
        let number_expect = expect.filter(|t| *t == Type::BigInt);
        match sign {
            "??" => {
                self.expr(left, expect);
                self.expr(right, expect.or(Some(left.ty)));
                self.not_a_range(left);
                self.not_a_range(right);
                match unify(left, right) {
                    Some(ty) => (ty, right.maybe_nothing),
                    None => {
                        self.mistakes.add(
                            right.pos,
                            format!(
                                "`??` gives a fallback of the same type, but `{}` is {} and `{}` \
                                 is {}.",
                                shown(left),
                                left.ty.plain(),
                                shown(right),
                                right.ty.plain()
                            ),
                        );
                        (Type::Unknown, true)
                    }
                }
            }
            "&&" | "||" => {
                self.expr(left, None);
                self.expr(right, None);
                let job = format!("`{sign}` joins two questions, each a yes or no");
                self.wants(left, Type::Bool, &job);
                self.wants(right, Type::Bool, &job);
                (Type::Bool, false)
            }
            "==" | "!=" => {
                self.expr(left, None);
                let right_expect = (left.ty == Type::BigInt).then_some(Type::BigInt);
                self.expr(right, right_expect);
                self.not_a_range(left);
                self.not_a_range(right);
                if left.ty != Type::Nothing
                    && right.ty != Type::Nothing
                    && unify(left, right).is_none()
                {
                    self.mistakes.add(
                        left.pos,
                        format!(
                            "`{}` is {} and `{}` is {}, so they can never be the same.",
                            shown(left),
                            left.ty.plain(),
                            shown(right),
                            right.ty.plain()
                        ),
                    );
                }
                (Type::Bool, false)
            }
            "<" | ">" | "<=" | ">=" => {
                self.expr(left, None);
                let right_expect = (left.ty == Type::BigInt).then_some(Type::BigInt);
                self.expr(right, right_expect);
                for side in [&**left, &**right] {
                    if side.ty == Type::Nothing {
                        self.mistakes.add(
                            side.pos,
                            format!("`nothing` can't be compared with `{sign}`: it means no value at all."),
                        );
                    } else if !side.ty.is_number() && side.ty != Type::Unknown {
                        self.mistakes.add(
                            side.pos,
                            format!(
                                "`{sign}` compares numbers, and `{}` is {}.",
                                shown(side),
                                side.ty.plain()
                            ),
                        );
                    }
                }
                if left.ty.is_number() && right.ty.is_number() && unify(left, right).is_none() {
                    self.mistakes.add(left.pos, big_and_float(left, right));
                }
                (Type::Bool, false)
            }
            _ => {
                self.expr(left, number_expect);
                let right_expect =
                    number_expect.or((left.ty == Type::BigInt).then_some(Type::BigInt));
                self.expr(right, right_expect);
                self.not_a_range(left);
                self.not_a_range(right);
                if sign == "+" && (left.ty == Type::Text || right.ty == Type::Text) {
                    return (Type::Text, false);
                }
                let mut ok = true;
                for side in [&**left, &**right] {
                    if !side.ty.is_number() && side.ty != Type::Unknown && side.ty != Type::Range {
                        self.not_maths(sign, side);
                        ok = false;
                    }
                }
                if !ok || left.ty == Type::Unknown || right.ty == Type::Unknown {
                    return (Type::Unknown, false);
                }
                if (sign == "/" || sign == "%") && is_zero(right) {
                    self.mistakes
                        .add(right.pos, "Numbers can't be divided by 0.");
                }
                match unify(left, right) {
                    None => {
                        self.mistakes.add(left.pos, big_and_float(left, right));
                        (Type::Unknown, false)
                    }
                    Some(_) if sign == "/" => (Type::Float, false),
                    Some(ty) => (ty, false),
                }
            }
        }
    }

    /// Whether a value fits where a value of type `target` goes, pointing it out if not. An
    /// `int` fits where a `float` or a `bigInt` goes, and is made into one.
    pub(super) fn fit(&mut self, target: Type, e: &mut Expr, subject: &str) {
        let ty = e.ty;
        if ty == target || ty == Type::Unknown || target == Type::Unknown || ty == Type::Nothing {
            return;
        }
        match (target, ty) {
            (Type::Float, Type::Int) => {}
            (Type::BigInt, Type::Int) => to_big(e),
            (_, Type::Range) => {}
            (Type::Int, Type::Float) => {
                let why = if matches!(&e.kind, ExprKind::Binary { sign: "/", .. }) {
                    " (`/` always gives a `float`)"
                } else {
                    ""
                };
                self.mistakes.add(
                    e.pos,
                    format!(
                        "{subject} is an `int`, but `{}` is a `float`{why}. Round it first: \
                         `.round()`, `.floor()` or `.ceil()`.",
                        shown(e)
                    ),
                );
            }
            (Type::Int, Type::BigInt) => self.mistakes.add(
                e.pos,
                format!(
                    "{subject} is an `int`, but `{}` is a `bigInt`, which can hold more than an \
                     `int` can.",
                    shown(e)
                ),
            ),
            (Type::Text, _) => self.mistakes.add(
                e.pos,
                format!(
                    "{subject} is text, but `{}` is {}. To make it text, put it in text: \
                     `\"{{{}}}\"`.",
                    shown(e),
                    ty.plain(),
                    shown(e)
                ),
            ),
            _ => self.mistakes.add(
                e.pos,
                format!(
                    "{subject} is {}, but `{}` is {}.",
                    target.plain(),
                    shown(e),
                    ty.plain()
                ),
            ),
        }
    }

    /// A statement that's only a value: it must be a method call, or it does nothing.
    pub(super) fn call_statement(&mut self, e: &mut Expr) {
        if matches!(e.kind, ExprKind::Call { .. }) {
            let (ty, maybe_nothing) = self.call(e, false);
            e.ty = ty;
            e.maybe_nothing = maybe_nothing;
            return;
        }
        self.expr(e, None);
        let message = match &e.kind {
            ExprKind::Tool { of, name, .. } => format!(
                "`{}` gives back a new value, but doesn't change `{}`. To keep it, write \
                 `{}: {}.{name}();`.",
                shown(e),
                shown(of),
                shown(of),
                shown(of)
            ),
            _ => format!(
                "`{}` works out a value but does nothing with it. To show it, write `print({});`.",
                shown(e),
                shown(e)
            ),
        };
        self.mistakes.add(e.pos, message);
    }

    /// A call to a method: its values are matched up with the method's, put in the method's
    /// order, and any left out are filled in with their defaults.
    fn call(&mut self, e: &mut Expr, as_value: bool) -> (Type, bool) {
        let pos = e.pos;
        let ExprKind::Call {
            name,
            args,
            written_order,
        } = &mut e.kind
        else {
            unreachable!("call() is only given calls");
        };
        let signature = match self.find(name) {
            Found::Method => self.methods.get(name.as_str()).cloned(),
            Found::Var(_) | Found::TooEarly(_) => {
                self.mistakes.add(
                    pos,
                    format!(
                        "`{name}` is a variable, not a method, so it can't be called with `( )`."
                    ),
                );
                None
            }
            Found::Unknown => {
                let message = self.unknown_name(name, true);
                self.mistakes.add(pos, message);
                None
            }
        };
        let Some(signature) = signature else {
            for arg in args.iter_mut() {
                self.expr(&mut arg.value, None);
            }
            return (Type::Unknown, true);
        };
        let params = &signature.params;
        let named = args.iter().filter(|a| a.name.is_some()).count();
        let mut placed: Vec<Option<Arg>> = (0..params.len()).map(|_| None).collect();
        let mut order = Vec::new();
        let written = std::mem::take(args);
        let mut ok = true;
        if named > 0 && named < written.len() {
            self.mistakes.add(
                pos,
                format!(
                    "A call names all of its values or none of them: `{name}( … )` names some."
                ),
            );
            ok = false;
        } else if named == 0 && written.len() > params.len() {
            self.mistakes.add(
                pos,
                format!(
                    "`{name}` takes {}, but this call gives {}.",
                    count(params.len()),
                    written.len()
                ),
            );
            ok = false;
        }
        for (i, mut arg) in written.into_iter().enumerate() {
            let slot = match &arg.name {
                None => Some(i),
                Some((arg_name, at)) => {
                    let slot = params.iter().position(|(p, _, _)| p == arg_name);
                    match slot {
                        None => {
                            let names: Vec<String> =
                                params.iter().map(|(p, _, _)| format!("`{p}`")).collect();
                            let has = if names.is_empty() {
                                "takes no values".to_string()
                            } else {
                                format!("takes {}", in_words(&names, "and"))
                            };
                            self.mistakes.add(
                                *at,
                                format!("`{name}` has no value called `{arg_name}`: it {has}."),
                            );
                            ok = false;
                        }
                        Some(s) if placed[s].is_some() => {
                            self.mistakes
                                .add(*at, format!("`{arg_name}` is named twice in this call."));
                            ok = false;
                        }
                        _ => {}
                    }
                    slot
                }
            };
            let expect = slot.and_then(|s| params.get(s)).map(|(_, t, _)| *t);
            self.expr(&mut arg.value, expect);
            self.not_a_range(&arg.value);
            if let Some((p, ty, _)) = slot.and_then(|s| params.get(s)) {
                self.fit(*ty, &mut arg.value, &format!("`{p}` in {name}( … )"));
            }
            if let Some(s) = slot.filter(|s| *s < placed.len() && placed[*s].is_none()) {
                order.push(s);
                arg.name = None;
                placed[s] = Some(arg);
            }
        }
        let mut filled = Vec::new();
        for (slot, (p, _, default)) in placed.into_iter().zip(params) {
            match (slot, default) {
                (Some(arg), _) => filled.push(arg),
                (None, Some(default)) => filled.push(Arg {
                    name: None,
                    value: default.clone(),
                }),
                (None, None) => {
                    if ok {
                        self.mistakes.add(
                            pos,
                            format!("`{name}` needs a value for `{p}`, which has no default."),
                        );
                    }
                    ok = false;
                }
            }
        }
        *args = filled;
        *written_order = order;
        match signature.gives {
            Some(ty) => (ty, true),
            None => {
                if as_value {
                    self.mistakes.add(
                        pos,
                        format!("`{name}` gives nothing back, so it can't be used as a value."),
                    );
                }
                (Type::Unknown, true)
            }
        }
    }

    /// A tool used on a value: `hp.round()`, `name.upper()`.
    fn tool(&mut self, e: &mut Expr) -> (Type, bool) {
        let ExprKind::Tool { of, name, args } = &mut e.kind else {
            unreachable!("tool() is only given tools");
        };
        self.expr(of, None);
        self.not_a_range(of);
        let of_ty = of.ty;
        if of_ty == Type::Nothing {
            self.mistakes.add(
                e.pos,
                format!("`nothing` has no tools, so `.{name}()` can't be used on it: it means no value at all."),
            );
            return (Type::Unknown, false);
        }
        // What the tool needs: the types it works on, its values, and what it gives back.
        let (works_on, takes, gives, maybe_nothing): (&[Type], &[Type], Type, bool) =
            match name.as_str() {
                "round" | "floor" | "ceil" => (&[Type::Int, Type::Float], &[], Type::Int, false),
                "decimals" => (&[Type::Int, Type::Float], &[Type::Int], Type::Text, false),
                "padded" => (&[Type::Int], &[Type::Int], Type::Text, false),
                "count" => (&[Type::Text], &[], Type::Int, false),
                "upper" | "lower" | "trim" => (&[Type::Text], &[], Type::Text, false),
                "contains" => (&[Type::Text], &[Type::Text], Type::Bool, false),
                "int" => (&[Type::Text], &[], Type::Int, true),
                "float" => (&[Type::Text], &[], Type::Float, true),
                "split" => {
                    self.mistakes.add(
                        e.pos,
                        "`.split()` gives an `Array`, and arrays aren't ready yet in this \
                         version of Veer.",
                    );
                    return (Type::Unknown, false);
                }
                _ => {
                    let tools = match of_ty {
                        Type::Int => "`round`, `floor`, `ceil`, `decimals` and `padded`",
                        Type::Float => "`round`, `floor`, `ceil` and `decimals`",
                        Type::Text => {
                            "`count`, `upper`, `lower`, `contains`, `split`, `trim`, `int` and \
                             `float`"
                        }
                        _ => "none",
                    };
                    let message = if of_ty == Type::Unknown {
                        format!("Veer has no tool called `.{name}()`.")
                    } else {
                        format!(
                            "Veer has no tool called `.{name}()` for {}. Its tools: {tools}.",
                            of_ty.plain()
                        )
                    };
                    self.mistakes.add(e.pos, message);
                    for arg in args.iter_mut() {
                        self.expr(arg, None);
                    }
                    return (Type::Unknown, false);
                }
            };
        if of_ty != Type::Unknown && !works_on.contains(&of_ty) {
            let on: Vec<String> = works_on.iter().map(|t| t.plain()).collect();
            self.mistakes.add(
                e.pos,
                format!(
                    "`.{name}()` works on {}, and `{}` is {}.",
                    in_words(&on, "or"),
                    shown(of),
                    of_ty.plain()
                ),
            );
        }
        if args.len() != takes.len() {
            let example = match name.as_str() {
                "decimals" => "`speed.decimals(2)`",
                "padded" => "`score.padded(3)`",
                "contains" => "`name.contains(\"Ad\")`",
                _ => "",
            };
            let message = if takes.is_empty() {
                format!("`.{name}()` takes no values: write `.{name}()`.")
            } else {
                format!("`.{name}()` takes one value, as in {example}.")
            };
            self.mistakes.add(e.pos, message);
        }
        for (arg, want) in args.iter_mut().zip(takes) {
            self.expr(arg, Some(*want));
            self.not_a_range(arg);
            self.fit(*want, arg, &format!("The value in `.{name}()`"));
        }
        for arg in args.iter_mut().skip(takes.len()) {
            self.expr(arg, None);
        }
        (gives, maybe_nothing)
    }
}

/// The type two values have together, for `??`, `either` and maths, making an `int` into a
/// `bigInt` beside one. `None` when they don't go together.
fn unify(a: &mut Expr, b: &mut Expr) -> Option<Type> {
    match (a.ty, b.ty) {
        (Type::Unknown, _) | (_, Type::Unknown) => Some(Type::Unknown),
        (Type::Nothing, t) | (t, Type::Nothing) => Some(t),
        (x, y) if x == y => Some(x),
        (Type::Int, Type::Float) | (Type::Float, Type::Int) => Some(Type::Float),
        (Type::Int, Type::BigInt) => {
            to_big(a);
            Some(Type::BigInt)
        }
        (Type::BigInt, Type::Int) => {
            to_big(b);
            Some(Type::BigInt)
        }
        _ => None,
    }
}

fn big_and_float(a: &Expr, b: &Expr) -> String {
    format!(
        "A `bigInt` and a `float` can't be mixed: `{}` is {} and `{}` is {}.",
        shown(a),
        a.ty.plain(),
        shown(b),
        b.ty.plain()
    )
}

/// Makes an `int` value into a `bigInt` one.
fn to_big(e: &mut Expr) {
    let pos = e.pos;
    let maybe_nothing = e.maybe_nothing;
    let inner = std::mem::replace(e, Expr::new(ExprKind::Nothing, pos));
    *e = Expr {
        kind: ExprKind::ToBig(Box::new(inner)),
        pos,
        ty: Type::BigInt,
        maybe_nothing,
    };
}

/// Whether a value is a written 0 (`0`, `0.0`, `-0`).
fn is_zero(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Int(digits) => digits.bytes().all(|b| b == b'0'),
        ExprKind::Float(f) => *f == 0.0,
        ExprKind::Unary { sign: "-", value } | ExprKind::Brackets(value) => is_zero(value),
        _ => false,
    }
}

fn count(n: usize) -> String {
    match n {
        0 => "no values".to_string(),
        1 => "1 value".to_string(),
        n => format!("{n} values"),
    }
}

/// A list in words: "`a`", "`a` and `b`", "`a`, `b` and `c`".
fn in_words(items: &[String], last: &str) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., final_one] => format!("{} {last} {final_one}", rest.join(", ")),
    }
}
