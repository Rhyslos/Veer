//! The checker finds mistakes the program's shape alone can't show, and works out the type of
//! every value, which the Luau writer needs (an `int` and a `float` show differently as text).

use crate::ast::{Expr, ExprKind, Program, Statement, Type};
use crate::mistake::Mistakes;

/// The biggest whole number an `int` holds (RULEBOOK section 3): as far as Luau holds whole
/// numbers exactly.
pub const INT_MAX: u64 = 9_007_199_254_740_991;

pub fn check(program: &mut Program, mistakes: &mut Mistakes) {
    for statement in &mut program.statements {
        match statement {
            Statement::Print { values, .. } => {
                for value in values {
                    expr(value, mistakes);
                }
            }
        }
    }
}

fn expr(e: &mut Expr, mistakes: &mut Mistakes) {
    e.ty = match &e.kind {
        ExprKind::Int { size, .. } => {
            if size.is_none_or(|n| n > INT_MAX) {
                mistakes.add(
                    e.pos,
                    "This whole number is too big for an `int`, which holds whole numbers up \
                     to 9,007,199,254,740,991, and down to minus that.",
                );
            }
            Type::Int
        }
        ExprKind::Float(f) => {
            if f.is_infinite() {
                mistakes.add(e.pos, "This number is too big for a `float`.");
            }
            Type::Float
        }
        ExprKind::Text(_) => Type::Text,
    };
}
