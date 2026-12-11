//! A field's or variable's starting value, when it's written out plainly: a number, text,
//! `true` or `false`, `nothing`, a vector, rotation or colour written as numbers, or one of a
//! state's options. An editor's Properties panel shows it; anything worked out from other
//! values has none (docs/editor-json.md).

use std::fmt::Write as _;

use crate::ast::{Expr, ExprKind, Type};
use crate::project::as_written;

/// A starting value written out plainly.
#[derive(Clone, Debug, PartialEq)]
pub enum Start {
    /// An `int`, its digits as written (with `-` in front for one below 0).
    Int(String),
    /// A `bigInt`, its digits.
    BigInt(String),
    Float(f64),
    Bool(bool),
    Text(String),
    Nothing,
    Vector2([f64; 2]),
    Vector3([f64; 3]),
    /// In degrees, as written.
    Rotation([f64; 3]),
    /// Red, green, blue and how see-through, each from 0 to 1 (a web code is turned into these).
    Colour([f64; 4]),
    Option {
        state: String,
        option: String,
    },
}

/// A number written out: whole (its digits) or not.
enum Number {
    Whole(String),
    Real(f64),
}

impl Number {
    fn float(&self) -> f64 {
        match self {
            Number::Whole(d) => d.parse().unwrap_or(f64::NAN),
            Number::Real(x) => *x,
        }
    }
}

fn number(e: &Expr) -> Option<Number> {
    match &e.kind {
        ExprKind::Brackets(inner) | ExprKind::ToBig(inner) => number(inner),
        ExprKind::Int(digits) => Some(Number::Whole(digits.replace('_', ""))),
        ExprKind::Float(x) => Some(Number::Real(*x)),
        ExprKind::Unary { sign: "-", value } => match number(value)? {
            Number::Whole(d) if d.starts_with('-') => Some(Number::Whole(d[1..].to_string())),
            Number::Whole(d) => Some(Number::Whole(format!("-{d}"))),
            Number::Real(x) => Some(Number::Real(-x)),
        },
        _ => None,
    }
}

/// The numbers of a list written out, when there are `count` (or, for a colour, 3 or 4).
fn numbers(e: &Expr, counts: &[usize]) -> Option<Vec<f64>> {
    let ExprKind::List(items) = &e.kind else {
        return None;
    };
    if !counts.contains(&items.len()) || items.iter().any(|i| i.key.is_some()) {
        return None;
    }
    items
        .iter()
        .map(|i| number(&i.value).map(|n| n.float()))
        .collect()
}

/// A colour's web code (`#87ceeb`, or `#87ceeb80` with how see-through).
fn web_code(text: &str) -> Option<[f64; 4]> {
    let digits = text.strip_prefix('#')?;
    if !(digits.len() == 6 || digits.len() == 8) || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let part = |i: usize| {
        digits
            .get(i..i + 2)
            .and_then(|h| u8::from_str_radix(h, 16).ok())
            .map(|n| f64::from(n) / 255.0)
    };
    Some([part(0)?, part(2)?, part(4)?, part(6).unwrap_or(1.0)])
}

/// The starting value `value` gives something of type `ty`, when it's written out plainly.
pub fn start_of(ty: &Type, value: &Expr, renamed: &[(String, String)]) -> Option<Start> {
    let value = match &value.kind {
        ExprKind::Brackets(inner) => return start_of(ty, inner, renamed),
        _ => value,
    };
    if matches!(value.kind, ExprKind::Nothing) {
        return Some(Start::Nothing);
    }
    Some(match ty {
        Type::Int => match number(value)? {
            Number::Whole(d) => Start::Int(d),
            Number::Real(_) => return None,
        },
        Type::BigInt => match number(value)? {
            Number::Whole(d) => Start::BigInt(d),
            Number::Real(_) => return None,
        },
        Type::Float => Start::Float(number(value)?.float()),
        Type::Bool => match value.kind {
            ExprKind::Bool(b) => Start::Bool(b),
            _ => return None,
        },
        Type::Text => match &value.kind {
            ExprKind::Text(t) => Start::Text(t.clone()),
            _ => return None,
        },
        Type::Vector2 => {
            let n = numbers(value, &[2])?;
            Start::Vector2([n[0], n[1]])
        }
        Type::Vector3 => {
            let n = numbers(value, &[3])?;
            Start::Vector3([n[0], n[1], n[2]])
        }
        Type::Rotation => {
            let n = numbers(value, &[3])?;
            Start::Rotation([n[0], n[1], n[2]])
        }
        Type::Colour => match &value.kind {
            ExprKind::Convert(inner) => match &inner.kind {
                ExprKind::Text(t) => Start::Colour(web_code(t)?),
                _ => return None,
            },
            _ => {
                let n = numbers(value, &[3, 4])?;
                Start::Colour([n[0], n[1], n[2], n.get(3).copied().unwrap_or(1.0)])
            }
        },
        Type::State(_) => match &value.kind {
            ExprKind::StateOption { state, path, .. } => Start::Option {
                state: as_written(state, renamed),
                option: path.clone(),
            },
            _ => return None,
        },
        _ => return None,
    })
}

/// A float as JSON, always with its point, so it reads as a float.
fn float_json(x: f64) -> String {
    if !x.is_finite() {
        return "null".to_string();
    }
    let s = format!("{x}");
    if s.contains('.') || s.contains('e') {
        s
    } else {
        format!("{s}.0")
    }
}

fn floats_json(list: &[f64]) -> String {
    let parts: Vec<String> = list.iter().map(|x| float_json(*x)).collect();
    format!("[{}]", parts.join(", "))
}

/// `{"kind": "float", "value": 5.0}`; `text` writes text as a JSON string.
pub fn as_json(start: &Start, text: impl Fn(&str) -> String) -> String {
    let mut out = String::new();
    let (kind, value) = match start {
        Start::Int(d) => ("int", d.trim_start_matches('+').to_string()),
        Start::BigInt(d) => ("bigInt", text(d)),
        Start::Float(x) => ("float", float_json(*x)),
        Start::Bool(b) => ("bool", b.to_string()),
        Start::Text(t) => ("string", text(t)),
        Start::Nothing => ("nothing", "null".to_string()),
        Start::Vector2(v) => ("Vector2", floats_json(v)),
        Start::Vector3(v) => ("Vector3", floats_json(v)),
        Start::Rotation(v) => ("Rotation", floats_json(v)),
        Start::Colour(v) => ("Colour", floats_json(v)),
        Start::Option { state, option } => {
            let _ = write!(
                out,
                "{{\"kind\": \"option\", \"state\": {}, \"value\": {}}}",
                text(state),
                text(option)
            );
            return out;
        }
    };
    let _ = write!(out, "{{\"kind\": \"{kind}\", \"value\": {value}}}");
    out
}
