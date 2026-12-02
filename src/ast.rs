//! A program's shape, as the parser builds it and the checker and Luau writer read it.
//!
//! The checker fills in what the parser can't know: each value's type, whether it might be
//! `nothing`, and where each name was made.

use crate::mistake::Pos;

pub struct Program {
    pub statements: Vec<Statement>,
    /// The line of the file's `end`.
    pub end_line: usize,
}

/// Statements between `{` and `}`.
pub struct Block {
    pub statements: Vec<Statement>,
    /// Where the `}` is, so the Luau that closes the block goes on its line.
    pub close: Pos,
}

pub enum Statement {
    /// `print(…);`: shows its values on one line, split by spaces.
    Print {
        pos: Pos,
        values: Vec<Expr>,
    },
    /// `lock int lives: 3;`
    Declare(Declare),
    /// `lives: 2;`, and `lives +: 1;` or `lives -: 1;`, which the parser writes out in full as
    /// `lives: lives + 1;`.
    Set {
        pos: Pos,
        name: String,
        value: Expr,
        /// `+:` or `-:`, when that's how it was written.
        short: Option<&'static str>,
    },
    /// A method called for what it does: `greet("Ada");`.
    Call(Expr),
    /// `is … ? then { } or is … ? then { } or { }`.
    Question {
        pos: Pos,
        asks: Vec<(Expr, Block)>,
        otherwise: Option<Block>,
    },
    Loop {
        pos: Pos,
        kind: LoopKind,
        body: Block,
    },
    Stop(Pos),
    Skip(Pos),
    Return {
        pos: Pos,
        value: Option<Expr>,
    },
    Method(Method),
}

impl Statement {
    pub fn pos(&self) -> Pos {
        match self {
            Statement::Print { pos, .. }
            | Statement::Set { pos, .. }
            | Statement::Question { pos, .. }
            | Statement::Loop { pos, .. }
            | Statement::Stop(pos)
            | Statement::Skip(pos)
            | Statement::Return { pos, .. } => *pos,
            Statement::Declare(d) => d.pos,
            Statement::Call(e) => e.pos,
            Statement::Method(m) => m.pos,
        }
    }
}

pub struct Declare {
    pub pos: Pos,
    pub lock: bool,
    pub ty: Type,
    pub name: String,
    pub name_pos: Pos,
    pub value: Expr,
}

pub enum LoopKind {
    /// `loop { }`: until `stop`.
    Forever,
    /// `loop 3 { }`
    Times(Expr),
    /// `loop (hp > 0) { }`
    While(Expr),
    /// `loop (int i: 0; i < 10; i +: 1) { }`
    Count {
        start: Box<Declare>,
        keep_going: Expr,
        change: Box<Statement>,
    },
    /// `loop (int i in 0..9 by 2) { }`, the range being an [`ExprKind::Range`].
    Range {
        ty: Type,
        ty_pos: Pos,
        name: String,
        name_pos: Pos,
        range: Expr,
    },
}

pub struct Method {
    pub pos: Pos,
    pub name: String,
    pub name_pos: Pos,
    /// What it gives back; `None` when it gives nothing back.
    pub gives: Option<Type>,
    pub params: Vec<Param>,
    pub body: Block,
}

pub struct Param {
    pub ty: Type,
    pub name: String,
    pub pos: Pos,
    /// The value used when a call leaves it out.
    pub default: Option<Expr>,
}

#[derive(Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub pos: Pos,
    /// Filled in by the checker.
    pub ty: Type,
    /// Whether it might be `nothing` while running. Filled in by the checker.
    pub maybe_nothing: bool,
}

impl Expr {
    pub fn new(kind: ExprKind, pos: Pos) -> Expr {
        Expr {
            kind,
            pos,
            ty: Type::Unknown,
            maybe_nothing: false,
        }
    }
}

/// One value in a call: `5`, or `damage: 5` when named.
#[derive(Clone)]
pub struct Arg {
    pub name: Option<(String, Pos)>,
    pub value: Expr,
}

#[derive(Clone)]
pub enum ExprKind {
    /// A whole number, with its digits as written.
    Int(String),
    Float(f64),
    Text(String),
    /// Text with values in it: plain pieces and values, in order.
    Template(Vec<TextPiece>),
    Bool(bool),
    Nothing,
    /// A variable.
    Name(String),
    /// A method called by its name: `greet("Ada")`.
    Call {
        name: String,
        args: Vec<Arg>,
        /// Filled in by the checker: for each value as written, which of the method's values it
        /// is. The checker also puts the values in the method's order, with defaults filled in.
        written_order: Vec<usize>,
    },
    /// A tool used on a value: `hp.round()`, `name.contains("Ad")`.
    Tool {
        of: Box<Expr>,
        name: String,
        args: Vec<Expr>,
    },
    /// `-x` or `not x`.
    Unary {
        sign: &'static str,
        value: Box<Expr>,
    },
    /// `a + b`, `a == b`, `a && b`, `a ?? b` and the like.
    Binary {
        sign: &'static str,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// `(…)`, kept so a mistake can show the value as it was written.
    Brackets(Box<Expr>),
    /// `either question? yes or no`
    Either {
        question: Box<Expr>,
        yes: Box<Expr>,
        no: Box<Expr>,
    },
    /// `1..6 by 2`, only in loops and after `in`.
    Range {
        from: Box<Expr>,
        to: Box<Expr>,
        by: Option<Box<Expr>>,
    },
    /// `hp in 1..5`
    In {
        value: Box<Expr>,
        range: Box<Expr>,
    },
    /// A whole number made into a `bigInt` where one is needed. Added by the checker.
    ToBig(Box<Expr>),
}

#[derive(Clone)]
pub enum TextPiece {
    Text(String),
    Value(Expr),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    /// Not worked out, because of a mistake already reported: fits anywhere, so one mistake
    /// doesn't cause others.
    Unknown,
    Int,
    BigInt,
    Float,
    Bool,
    Text,
    /// The value `nothing` written on its own, which fits any type.
    Nothing,
    /// A range, `1..6`, which only goes in loops and after `in`.
    Range,
}

impl Type {
    /// From a type's word: `int` → `Int`.
    pub fn from_word(word: &str) -> Option<Type> {
        Some(match word {
            "int" => Type::Int,
            "bigInt" => Type::BigInt,
            "float" => Type::Float,
            "bool" => Type::Bool,
            "string" => Type::Text,
            _ => return None,
        })
    }

    /// The type as written in Veer, for mistakes: `int`, `string`.
    pub fn word(self) -> &'static str {
        match self {
            Type::Unknown => "value",
            Type::Int => "int",
            Type::BigInt => "bigInt",
            Type::Float => "float",
            Type::Bool => "bool",
            Type::Text => "string",
            Type::Nothing => "nothing",
            Type::Range => "range",
        }
    }

    /// The type in plain words, with "a" or "an": "an `int`", "text".
    pub fn plain(self) -> String {
        match self {
            Type::Unknown => "a value".to_string(),
            Type::Int => "an `int`".to_string(),
            Type::Text => "text".to_string(),
            Type::Nothing => "`nothing`".to_string(),
            Type::Range => "a range".to_string(),
            other => format!("a `{}`", other.word()),
        }
    }

    pub fn is_number(self) -> bool {
        matches!(self, Type::Int | Type::BigInt | Type::Float)
    }

    pub fn is_whole(self) -> bool {
        matches!(self, Type::Int | Type::BigInt)
    }
}

/// A value written back as Veer, for mistakes and for messages while running:
/// "lives is nothing, so 1 can't be taken from it."
pub fn shown(e: &Expr) -> String {
    match &e.kind {
        ExprKind::Int(digits) => digits.clone(),
        ExprKind::Float(f) => {
            let s = format!("{f}");
            if s.contains('.') || s.contains('e') || s.contains("inf") {
                s
            } else {
                format!("{s}.0")
            }
        }
        ExprKind::Text(t) => format!("\"{t}\""),
        ExprKind::Template(_) => "the text".to_string(),
        ExprKind::Bool(b) => b.to_string(),
        ExprKind::Nothing => "nothing".to_string(),
        ExprKind::Name(name) => name.clone(),
        ExprKind::Call { name, args, .. } => {
            if args.is_empty() {
                format!("{name}()")
            } else {
                format!("{name}(…)")
            }
        }
        ExprKind::Tool { of, name, args } => {
            let dots = if args.is_empty() { "" } else { "…" };
            format!("{}.{name}({dots})", shown(of))
        }
        ExprKind::Unary { sign: "not", value } => format!("not {}", shown(value)),
        ExprKind::Unary { sign, value } => format!("{sign}{}", shown(value)),
        ExprKind::Binary { sign, left, right } => {
            format!("{} {sign} {}", shown(left), shown(right))
        }
        ExprKind::Brackets(inner) => format!("({})", shown(inner)),
        ExprKind::Either { .. } => "the either".to_string(),
        ExprKind::Range { from, to, by } => match by {
            Some(by) => format!("{}..{} by {}", shown(from), shown(to), shown(by)),
            None => format!("{}..{}", shown(from), shown(to)),
        },
        ExprKind::In { value, range } => format!("{} in {}", shown(value), shown(range)),
        ExprKind::ToBig(inner) => shown(inner),
    }
}
