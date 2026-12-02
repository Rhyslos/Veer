//! A program's shape, as the parser builds it and the checker and Luau writer read it.

use crate::mistake::Pos;

pub struct Program {
    pub statements: Vec<Statement>,
}

pub enum Statement {
    /// `print(…);`: shows its values on one line, split by spaces.
    Print { pos: Pos, values: Vec<Expr> },
}

impl Statement {
    pub fn pos(&self) -> Pos {
        match self {
            Statement::Print { pos, .. } => *pos,
        }
    }
}

pub struct Expr {
    pub kind: ExprKind,
    pub pos: Pos,
    /// Filled in by the checker.
    pub ty: Type,
}

impl Expr {
    pub fn new(kind: ExprKind, pos: Pos) -> Expr {
        Expr {
            kind,
            pos,
            ty: Type::Unknown,
        }
    }
}

pub enum ExprKind {
    /// A whole number. `size` is `None` when it was too big to read at all.
    Int {
        size: Option<u64>,
        negative: bool,
    },
    Float(f64),
    Text(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    /// Not worked out yet.
    Unknown,
    Int,
    Float,
    Text,
}
