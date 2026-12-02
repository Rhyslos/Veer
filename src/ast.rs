//! A program's shape, as the parser builds it and the checker and Luau writer read it.
//!
//! The checker fills in what the parser can't know: each value's type, whether it might be
//! `nothing`, and where each name was made.

use std::rc::Rc;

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
    /// `state GameState = [MainMenu, ActiveGame [Exploration, Combat]];`
    State(StateDef),
    /// `check mood { when Calm { … } when Angry { … } }`
    Check {
        pos: Pos,
        subject: Expr,
        whens: Vec<When>,
    },
}

/// A state and its options, as written.
pub struct StateDef {
    pub pos: Pos,
    pub name: String,
    pub name_pos: Pos,
    pub options: Vec<OptionDef>,
}

/// One of a state's options, with the options inside it.
pub struct OptionDef {
    pub name: String,
    pub pos: Pos,
    pub inner: Vec<OptionDef>,
}

/// `when ActiveGame.Combat { … }` in a `check`.
pub struct When {
    pub pos: Pos,
    /// The option's path from its state, as written: `["ActiveGame", "Combat"]`.
    pub path: Vec<String>,
    pub path_pos: Pos,
    pub body: Block,
    /// Filled in by the checker: every option this `when` runs for (its own, and those inside
    /// it with no `when` of their own), as paths: `"ActiveGame.Combat"`.
    pub covers: Vec<String>,
}

impl When {
    /// A `when` that couldn't be read, already pointed out: it keeps the `check` from
    /// pointing out options as missing because of it.
    pub fn broken(pos: Pos) -> When {
        When {
            pos,
            path: Vec::new(),
            path_pos: pos,
            body: Block {
                statements: Vec::new(),
                close: pos,
            },
            covers: Vec::new(),
        }
    }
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
            Statement::State(d) => d.pos,
            Statement::Check { pos, .. } => *pos,
        }
    }
}

pub struct Declare {
    pub pos: Pos,
    pub lock: bool,
    pub ty: Type,
    pub ty_pos: Pos,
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
    /// `loop (int i in 0..9 by 2) { }`, over an [`ExprKind::Range`], or
    /// `loop (Mood m in Mood) { }`, over a state's options (then `over` is the state's name,
    /// given the state's type by the checker).
    In {
        ty: Type,
        ty_pos: Pos,
        name: String,
        name_pos: Pos,
        over: Expr,
    },
}

pub struct Method {
    pub pos: Pos,
    pub name: String,
    pub name_pos: Pos,
    /// What it gives back, and where its type is written; `None` when it gives nothing back.
    pub gives: Option<(Type, Pos)>,
    pub params: Vec<Param>,
    pub body: Block,
}

pub struct Param {
    pub ty: Type,
    pub ty_pos: Pos,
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
    /// `a.b` without brackets: the parser can't tell what it is, so the checker works it out.
    /// Today that's a state's option (`GameState.ActiveGame`), which the checker makes into
    /// an [`ExprKind::StateOption`].
    Field {
        of: Box<Expr>,
        name: String,
        name_pos: Pos,
    },
    /// One of a state's options: `GameState.ActiveGame.Combat` is state `GameState`, path
    /// `ActiveGame.Combat`. Made by the checker.
    StateOption {
        state: String,
        path: String,
    },
    /// A one-line check: `mood is? Calm: "relaxed" | Angry: "furious"`.
    Pick {
        subject: Box<Expr>,
        branches: Vec<Branch>,
    },
}

/// One option of a one-line check, and its value: `Calm: "relaxed"`.
#[derive(Clone)]
pub struct Branch {
    pub path: Vec<String>,
    pub pos: Pos,
    pub value: Expr,
    /// Filled in by the checker, as for [`When::covers`].
    pub covers: Vec<String>,
}

#[derive(Clone)]
pub enum TextPiece {
    Text(String),
    Value(Expr),
}

#[derive(Clone, Debug, PartialEq, Eq)]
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
    /// One of the options of the state with this name. The parser takes any name written as
    /// a type to be a state's; the checker points out names that aren't.
    State(Rc<str>),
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

    /// The type as written in Veer, for mistakes: `int`, `string`, `Mood`.
    pub fn word(&self) -> String {
        match self {
            Type::State(name) => name.to_string(),
            other => other.builtin_word().to_string(),
        }
    }

    fn builtin_word(&self) -> &'static str {
        match self {
            Type::State(_) => "state",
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
    pub fn plain(&self) -> String {
        match self {
            Type::Unknown => "a value".to_string(),
            Type::Int => "an `int`".to_string(),
            Type::Text => "text".to_string(),
            Type::Nothing => "`nothing`".to_string(),
            Type::Range => "a range".to_string(),
            Type::State(name) => format!("a `{name}`"),
            other => format!("a `{}`", other.word()),
        }
    }

    pub fn is_number(&self) -> bool {
        matches!(self, Type::Int | Type::BigInt | Type::Float)
    }

    pub fn is_whole(&self) -> bool {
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
        ExprKind::Field { of, name, .. } => format!("{}.{name}", shown(of)),
        ExprKind::StateOption { state, path } => format!("{state}.{path}"),
        ExprKind::Pick { subject, .. } => format!("{} is? …", shown(subject)),
    }
}
