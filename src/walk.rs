//! Going through every value in a program, however deep inside blocks, methods, modules and
//! other values it is: for questions about a whole program, like whether it uses `Save`.

use crate::ast::{BlockBody, Expr, ExprKind, LoopKind, Statement, TextPiece, WaitKind};

/// Calls `f` on every value in `statements`, and every value inside those.
pub fn each_expr(statements: &[&Statement], f: &mut dyn FnMut(&Expr)) {
    for s in statements {
        statement(s, f);
    }
}

fn block(statements: &[Statement], f: &mut dyn FnMut(&Expr)) {
    for s in statements {
        statement(s, f);
    }
}

fn statement(s: &Statement, f: &mut dyn FnMut(&Expr)) {
    match s {
        Statement::Print { values, .. } => values.iter().for_each(|v| expr(v, f)),
        Statement::Declare(d) => expr(&d.value, f),
        Statement::Set { value, .. } => expr(value, f),
        Statement::Call(e) => expr(e, f),
        Statement::Question {
            asks, otherwise, ..
        } => {
            for (q, b) in asks {
                expr(q, f);
                block(&b.statements, f);
            }
            if let Some(b) = otherwise {
                block(&b.statements, f);
            }
        }
        Statement::Loop { kind, body, .. } => {
            match kind {
                LoopKind::Forever => {}
                LoopKind::Times(e) | LoopKind::While(e) => expr(e, f),
                LoopKind::Count {
                    start,
                    keep_going,
                    change,
                } => {
                    expr(&start.value, f);
                    expr(keep_going, f);
                    statement(change, f);
                }
                LoopKind::In { over, .. } => expr(over, f),
            }
            block(&body.statements, f);
        }
        Statement::Stop(_) | Statement::Skip(_) | Statement::Quit(_) | Statement::Strict(_) => {}
        Statement::Return { value, .. } => {
            if let Some(v) = value {
                expr(v, f);
            }
        }
        Statement::Method(m) => {
            m.params
                .iter()
                .filter_map(|p| p.default.as_ref())
                .for_each(|d| expr(d, f));
            block(&m.body.statements, f);
        }
        Statement::State(_) | Statement::Data(_) | Statement::Event(_) => {}
        Statement::Ability(d) => {
            for m in &d.methods {
                m.params
                    .iter()
                    .filter_map(|p| p.default.as_ref())
                    .for_each(|d| expr(d, f));
            }
        }
        Statement::Check { subject, whens, .. } => {
            expr(subject, f);
            for w in whens {
                block(&w.body.statements, f);
            }
        }
        Statement::Choose {
            subject, cases, or, ..
        } => {
            if let Some(subject) = subject {
                expr(subject, f);
            }
            for c in cases {
                c.tests.iter().for_each(|t| expr(t, f));
                block(&c.then.statements, f);
            }
            if let Some((_, b)) = or {
                block(&b.statements, f);
            }
        }
        Statement::Module(d) => {
            if let Some(has) = &d.has {
                for field in &has.fields {
                    if let Some(v) = &field.value {
                        expr(v, f);
                    }
                }
                if let Some((_, v)) = &has.state {
                    expr(v, f);
                }
            }
            for m in &d.methods {
                m.params
                    .iter()
                    .filter_map(|p| p.default.as_ref())
                    .for_each(|d| expr(d, f));
                block(&m.body.statements, f);
            }
            for r in &d.reactions {
                block(&r.body.statements, f);
            }
            for l in &d.links {
                expr(&l.event, f);
                expr(&l.method, f);
            }
        }
        Statement::SetField { target, value, .. } | Statement::SetIndex { target, value, .. } => {
            expr(target, f);
            expr(value, f);
        }
        Statement::Destroy { value, .. } => expr(value, f),
        Statement::Attach(a) => a.entries.iter().for_each(|e| expr(&e.value, f)),
        Statement::Send { args, .. } => args.iter().for_each(|a| expr(&a.value, f)),
        Statement::Link(l) => {
            expr(&l.event, f);
            expr(&l.method, f);
        }
        Statement::Wait { kind, .. } => match kind {
            WaitKind::Seconds(e) => expr(e, f),
            WaitKind::Until {
                question, limit, ..
            } => {
                expr(question, f);
                if let Some(l) = limit {
                    expr(l, f);
                }
            }
        },
        Statement::Tween(t) => tween(t, f),
        Statement::Try(t) => {
            block(&t.body.statements, f);
            block(&t.handler.statements, f);
        }
        Statement::Assert { value, message, .. } => {
            expr(value, f);
            if let Some(m) = message {
                expr(m, f);
            }
        }
        Statement::Test(t) => block(&t.body.statements, f),
    }
}

/// Calls `f` on every statement in `statements`, and every statement inside those: in blocks,
/// and in blocks inside values (blocks made on the spot, timers). Some may be visited twice.
pub fn each_statement(statements: &[Statement], f: &mut dyn FnMut(&Statement)) {
    for s in statements {
        f(s);
        let inner: Vec<&[Statement]> = match s {
            Statement::Question {
                asks, otherwise, ..
            } => asks
                .iter()
                .map(|(_, b)| b.statements.as_slice())
                .chain(otherwise.iter().map(|b| b.statements.as_slice()))
                .collect(),
            Statement::Loop { kind, body, .. } => {
                if let LoopKind::Count { change, .. } = kind {
                    f(change);
                }
                vec![body.statements.as_slice()]
            }
            Statement::Check { whens, .. } => {
                whens.iter().map(|w| w.body.statements.as_slice()).collect()
            }
            Statement::Choose { cases, or, .. } => cases
                .iter()
                .map(|c| c.then.statements.as_slice())
                .chain(or.iter().map(|(_, b)| b.statements.as_slice()))
                .collect(),
            Statement::Try(t) => vec![
                t.body.statements.as_slice(),
                t.handler.statements.as_slice(),
            ],
            Statement::Test(t) => vec![t.body.statements.as_slice()],
            Statement::Method(m) => vec![m.body.statements.as_slice()],
            _ => Vec::new(),
        };
        for b in inner {
            each_statement(b, f);
        }
        let mut found: Vec<Vec<Statement>> = Vec::new();
        statement(s, &mut |e| match &e.kind {
            ExprKind::Block {
                body: BlockBody::Statements(b),
                ..
            }
            | ExprKind::Timer { body: b, .. } => found.push(b.statements.clone()),
            _ => {}
        });
        for b in &found {
            each_statement(b, f);
        }
    }
}

/// Calls `f` on `e` and every value inside it.
fn tween(t: &crate::ast::TweenDef, f: &mut dyn FnMut(&Expr)) {
    expr(&t.target, f);
    expr(&t.value, f);
    expr(&t.over, f);
    if let Some(count) = t.count() {
        expr(count, f);
    }
}

pub fn expr(e: &Expr, f: &mut dyn FnMut(&Expr)) {
    f(e);
    match &e.kind {
        ExprKind::Int(_)
        | ExprKind::Float(_)
        | ExprKind::Text(_)
        | ExprKind::Bool(_)
        | ExprKind::Nothing
        | ExprKind::Name(_)
        | ExprKind::Me
        | ExprKind::SelfWord
        | ExprKind::Held(_)
        | ExprKind::ModuleName(_)
        | ExprKind::BlueprintValue(_)
        | ExprKind::StateOption { .. }
        | ExprKind::Library(_)
        | ExprKind::LibValue { .. }
        | ExprKind::Delta => {}
        ExprKind::Template(pieces) => {
            for p in pieces {
                if let TextPiece::Value(v, _) = p {
                    expr(v, f);
                }
            }
        }
        ExprKind::Call { args, .. } => args.iter().for_each(|a| expr(&a.value, f)),
        ExprKind::Tool { of, args, .. }
        | ExprKind::ModuleCall { of, args, .. }
        | ExprKind::CallValue { of, args, .. } => {
            expr(of, f);
            args.iter().for_each(|a| expr(&a.value, f));
        }
        ExprKind::New { fields, kind, .. } => {
            if let Some(kind) = kind {
                expr(kind, f);
            }
            fields.iter().for_each(|(_, _, v)| expr(v, f));
        }
        ExprKind::FieldOf { of, .. }
        | ExprKind::Field { of, .. }
        | ExprKind::Part { of, .. }
        | ExprKind::DataField { of, .. }
        | ExprKind::Attached { of, .. } => expr(of, f),
        ExprKind::MethodValue { of, .. } => {
            if let Some(of) = of {
                expr(of, f);
            }
        }
        ExprKind::Like { value, .. }
        | ExprKind::Unary { value, .. }
        | ExprKind::In { value, .. } => {
            expr(value, f);
            if let ExprKind::In { range, .. } = &e.kind {
                expr(range, f);
            }
        }
        ExprKind::Block { params, body } => {
            params
                .iter()
                .filter_map(|p| p.default.as_ref())
                .for_each(|d| expr(d, f));
            match body {
                BlockBody::Statements(b) => block(&b.statements, f),
                BlockBody::Value(v) => expr(v, f),
            }
        }
        ExprKind::Binary { left, right, .. } => {
            expr(left, f);
            expr(right, f);
        }
        ExprKind::Brackets(v) | ExprKind::ToBig(v) | ExprKind::Convert(v) | ExprKind::Await(v) => {
            expr(v, f)
        }
        ExprKind::Either { question, yes, no } => {
            expr(question, f);
            expr(yes, f);
            expr(no, f);
        }
        ExprKind::Range { from, to, by } => {
            expr(from, f);
            expr(to, f);
            if let Some(by) = by {
                expr(by, f);
            }
        }
        ExprKind::Pick { subject, branches } => {
            expr(subject, f);
            branches.iter().for_each(|b| expr(&b.value, f));
        }
        ExprKind::Choose {
            subject, cases, or, ..
        } => {
            if let Some(subject) = subject {
                expr(subject, f);
            }
            for c in cases {
                c.tests.iter().for_each(|t| expr(t, f));
                expr(&c.then, f);
            }
            if let Some((_, v)) = or {
                expr(v, f);
            }
        }
        ExprKind::List(items) => {
            for i in items {
                if let Some(k) = &i.key {
                    expr(k, f);
                }
                expr(&i.value, f);
            }
        }
        ExprKind::Index { of, keys } => {
            expr(of, f);
            keys.iter().for_each(|k| expr(k, f));
        }
        ExprKind::DataValue(fields) => fields.iter().for_each(|(_, _, v)| expr(v, f)),
        ExprKind::Together { tasks, .. } => tasks.iter().for_each(|t| expr(t, f)),
        ExprKind::Timer { seconds, body, .. } => {
            expr(seconds, f);
            block(&body.statements, f);
        }
        ExprKind::Tween(t) => tween(t, f),
    }
}
