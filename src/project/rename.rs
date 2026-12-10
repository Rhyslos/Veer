//! Giving names their inside names, before a program's files are joined into one.
//!
//! Two files can each have something of the same name that's their own (a `method helper()`
//! in each, say). Once the files are joined, each needs a name of its own, so the one that
//! would clash is known inside by another (`helper__enemies`), in its own file and in every
//! file that imports it. Names are only changed where they mean something made at the top of
//! a file: a variable, a method, a state, a module, an ability, a data block or a game-wide
//! event. A
//! module's own fields, methods and events, data blocks' values, options, and named values in
//! calls keep their names. Messages show names as written again.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::ast::{
    Block, BlockBody, Declare, Expr, ExprKind, LoopKind, MethodType, Param, Statement, TextPiece,
    Type, TypedUse, WaitKind,
};

/// What a module that takes types becomes, given them: see [`Names::filled`].
pub type Filling<'a> = dyn Fn(&TypedUse) -> Option<Type> + 'a;

/// What a file's names mean: the inside name of each name it uses that was changed.
pub struct Names<'a> {
    pub map: &'a HashMap<String, String>,
    /// For each module, by its inside name: its own fields, methods and events, and those it
    /// gets with `like`, which keep their names inside it.
    pub members: &'a HashMap<String, HashSet<String>>,
    /// Types put in place of names written as types: for filling in a module that takes
    /// types, `T` becomes `Bullet` (see `checker/typed.rs`). Empty when joining files.
    pub types: &'a HashMap<String, Type>,
    /// What a module that takes types, given them (`Pool(Bullet)`), becomes: the module the
    /// checker makes for it. `None` when joining files, and for a use it leaves as written.
    pub filled: Option<&'a Filling<'a>>,
}

struct Renamer<'a> {
    names: &'a Names<'a>,
    /// The members of the module whose insides are being renamed.
    members: Option<&'a HashSet<String>>,
}

/// Renames the names in a file's statements.
pub fn rename(statements: &mut [Statement], names: &Names) {
    let mut r = Renamer {
        names,
        members: None,
    };
    for s in statements {
        r.statement(s);
    }
}

impl<'a> Renamer<'a> {
    fn name(&self, n: &mut String) {
        if self.members.is_some_and(|m| m.contains(n.as_str())) {
            return;
        }
        if let Some(inside) = self.names.map.get(n.as_str()) {
            *n = inside.clone();
        }
    }

    /// A name that only ever means something at the top of a file: a module's or a data
    /// block's, never a member.
    fn top_name(&self, n: &mut String) {
        if let Some(inside) = self.names.map.get(n.as_str()) {
            *n = inside.clone();
        }
    }

    fn ty(&self, ty: &mut Type) {
        match ty {
            Type::Named(n) => {
                if let Some(put) = self.names.types.get(&**n) {
                    *ty = put.clone();
                } else if let Some(inside) = self.names.map.get(&**n) {
                    *n = Rc::from(inside.as_str());
                }
            }
            Type::Blueprint(Some(n)) => {
                if let Some(inside) = self.names.map.get(&**n) {
                    *n = Rc::from(inside.as_str());
                }
            }
            Type::Typed(t) => {
                let mut t2 = (**t).clone();
                if let Some(inside) = self.names.map.get(&*t2.name) {
                    t2.name = Rc::from(inside.as_str());
                }
                for a in &mut t2.args {
                    self.ty(a);
                }
                if let Some(filled) = self.names.filled.and_then(|f| f(&t2)) {
                    *ty = filled;
                    return;
                }
                *t = Rc::new(t2);
            }
            Type::Array(item) | Type::Grid(item) => {
                let mut inner = (**item).clone();
                self.ty(&mut inner);
                *item = Rc::new(inner);
            }
            Type::Method(m) => {
                let mut params = m.params.clone();
                for p in &mut params {
                    self.ty(p);
                }
                let mut gives = m.gives.clone();
                if let Some(g) = &mut gives {
                    self.ty(g);
                }
                *m = Rc::new(MethodType {
                    is_async: m.is_async,
                    params,
                    names: m.names.clone(),
                    gives,
                });
            }
            _ => {}
        }
    }

    fn block(&mut self, b: &mut Block) {
        for s in &mut b.statements {
            self.statement(s);
        }
    }

    fn declare(&mut self, d: &mut Declare) {
        self.ty(&mut d.ty);
        self.name(&mut d.name);
        self.expr(&mut d.value);
    }

    fn params(&mut self, params: &mut [Param]) {
        for p in params {
            self.ty(&mut p.ty);
            self.name(&mut p.name);
            if let Some(d) = &mut p.default {
                self.expr(d);
            }
        }
    }

    fn statement(&mut self, s: &mut Statement) {
        match s {
            Statement::Print { values, .. } => values.iter_mut().for_each(|v| self.expr(v)),
            Statement::Declare(d) => self.declare(d),
            Statement::Set { name, value, .. } => {
                self.name(name);
                self.expr(value);
            }
            Statement::Call(e) | Statement::Destroy { value: e, .. } => self.expr(e),
            Statement::Question {
                asks, otherwise, ..
            } => {
                for (q, b) in asks {
                    self.expr(q);
                    self.block(b);
                }
                if let Some(b) = otherwise {
                    self.block(b);
                }
            }
            Statement::Loop { kind, body, .. } => {
                match kind {
                    LoopKind::Forever => {}
                    LoopKind::Times(e) | LoopKind::While(e) => self.expr(e),
                    LoopKind::Count {
                        start,
                        keep_going,
                        change,
                    } => {
                        self.declare(start);
                        self.expr(keep_going);
                        self.statement(change);
                    }
                    LoopKind::In { vars, over } => {
                        for v in vars {
                            self.ty(&mut v.ty);
                            self.name(&mut v.name);
                        }
                        self.expr(over);
                    }
                }
                self.block(body);
            }
            Statement::Stop(_) | Statement::Skip(_) | Statement::Quit(_) | Statement::Strict(_) => {
            }
            Statement::Return { value, .. } => {
                if let Some(v) = value {
                    self.expr(v);
                }
            }
            Statement::Method(m) => {
                self.name(&mut m.name);
                if let Some((ty, _)) = &mut m.gives {
                    self.ty(ty);
                }
                self.params(&mut m.params);
                self.block(&mut m.body);
            }
            Statement::State(d) => self.top_name(&mut d.name),
            Statement::Check { subject, whens, .. } => {
                self.expr(subject);
                for w in whens {
                    self.block(&mut w.body);
                }
            }
            Statement::Choose {
                subject, cases, or, ..
            } => {
                if let Some(subject) = subject {
                    self.expr(subject);
                }
                for c in cases {
                    c.tests.iter_mut().for_each(|t| self.expr(t));
                    self.block(&mut c.then);
                }
                if let Some((_, b)) = or {
                    self.block(b);
                }
            }
            Statement::Module(d) => {
                self.top_name(&mut d.name);
                if let Some((like, _)) = &mut d.like {
                    self.top_name(like);
                }
                for t in &mut d.like_with {
                    self.ty(t);
                }
                if let (Some(filled), Some((like, _))) = (self.names.filled, &mut d.like) {
                    if !d.like_with.is_empty() {
                        let used = TypedUse {
                            name: Rc::from(like.as_str()),
                            args: d.like_with.clone(),
                        };
                        if let Some(Type::Named(n) | Type::Module(n)) = filled(&used) {
                            *like = n.to_string();
                            d.like_with.clear();
                        }
                    }
                }
                for (ability, _) in &mut d.can {
                    self.top_name(ability);
                }
                for p in &mut d.takes {
                    if let Some((limit, _)) = &mut p.limit {
                        self.top_name(limit);
                    }
                }
                let outer = self.members;
                self.members = self.names.members.get(&d.name);
                if let Some((_, init)) = &mut d.init {
                    self.block(init);
                }
                if let Some(has) = &mut d.has {
                    for f in &mut has.fields {
                        self.ty(&mut f.ty);
                        if let Some(v) = &mut f.value {
                            self.expr(v);
                        }
                    }
                    if let Some((_, v)) = &mut has.state {
                        self.expr(v);
                    }
                }
                for m in &mut d.methods {
                    if let Some((ty, _)) = &mut m.gives {
                        self.ty(ty);
                    }
                    self.params(&mut m.params);
                    self.block(&mut m.body);
                }
                for r in &mut d.reactions {
                    self.block(&mut r.body);
                }
                for e in &mut d.events {
                    for p in &mut e.params {
                        self.ty(&mut p.ty);
                    }
                }
                for l in &mut d.links {
                    self.expr(&mut l.event);
                    self.expr(&mut l.method);
                }
                self.members = outer;
            }
            Statement::SetField { target, value, .. }
            | Statement::SetIndex { target, value, .. } => {
                self.expr(target);
                self.expr(value);
            }
            Statement::Ability(d) => {
                self.top_name(&mut d.name);
                for (ability, _) in &mut d.can {
                    self.top_name(ability);
                }
                for m in &mut d.methods {
                    if let Some((ty, _)) = &mut m.gives {
                        self.ty(ty);
                    }
                    self.params(&mut m.params);
                }
            }
            Statement::Data(d) => {
                self.top_name(&mut d.name);
                for v in &mut d.values {
                    self.ty(&mut v.ty);
                }
            }
            Statement::Attach(a) => {
                self.top_name(&mut a.data);
                self.top_name(&mut a.state);
                for e in &mut a.entries {
                    self.expr(&mut e.value);
                }
            }
            Statement::Event(d) => {
                self.top_name(&mut d.name);
                for p in &mut d.params {
                    self.ty(&mut p.ty);
                }
            }
            Statement::Send { name, args, .. } => {
                self.name(name);
                args.iter_mut().for_each(|a| self.expr(&mut a.value));
            }
            Statement::Link(l) => {
                self.expr(&mut l.event);
                self.expr(&mut l.method);
            }
            Statement::Wait { kind, .. } => match kind {
                WaitKind::Seconds(e) => self.expr(e),
                WaitKind::Until {
                    question, limit, ..
                } => {
                    self.expr(question);
                    if let Some(l) = limit {
                        self.expr(l);
                    }
                }
            },
            Statement::Tween(t) => self.tween(t),
            Statement::Try(t) => {
                self.block(&mut t.body);
                self.ty(&mut t.ty);
                self.name(&mut t.name);
                self.block(&mut t.handler);
            }
            Statement::Assert { value, message, .. } => {
                self.expr(value);
                if let Some(m) = message {
                    self.expr(m);
                }
            }
            Statement::Test(t) => self.block(&mut t.body),
        }
    }

    fn tween(&mut self, t: &mut crate::ast::TweenDef) {
        self.expr(&mut t.target);
        self.expr(&mut t.value);
        self.expr(&mut t.over);
        if let Some(count) = t.count_mut() {
            self.expr(count);
        }
    }

    fn expr(&mut self, e: &mut Expr) {
        match &mut e.kind {
            ExprKind::Name(n) => self.name(n),
            ExprKind::Call { name, args, .. } => {
                self.name(name);
                args.iter_mut().for_each(|a| self.expr(&mut a.value));
            }
            ExprKind::Tool { of, args, .. }
            | ExprKind::ModuleCall { of, args, .. }
            | ExprKind::CallValue { of, args, .. } => {
                self.expr(of);
                args.iter_mut().for_each(|a| self.expr(&mut a.value));
            }
            ExprKind::New {
                kind: Some(kind),
                fields,
                ..
            } => {
                self.expr(kind);
                fields.iter_mut().for_each(|(_, _, v)| self.expr(v));
            }
            ExprKind::New { module, fields, .. } => {
                self.top_name(module);
                fields.iter_mut().for_each(|(_, _, v)| self.expr(v));
            }
            ExprKind::Like { value, module, .. } => {
                self.expr(value);
                self.top_name(module);
            }
            ExprKind::BlueprintValue(module) => self.top_name(module),
            ExprKind::Block { params, body } => {
                self.params(params);
                match body {
                    BlockBody::Statements(b) => self.block(b),
                    BlockBody::Value(v) => self.expr(v),
                }
            }
            ExprKind::Template(pieces) => {
                for p in pieces {
                    if let TextPiece::Value(v, _) = p {
                        self.expr(v);
                    }
                }
            }
            ExprKind::Field { of, .. }
            | ExprKind::FieldOf { of, .. }
            | ExprKind::Part { of, .. }
            | ExprKind::DataField { of, .. }
            | ExprKind::Attached { of, .. } => self.expr(of),
            ExprKind::Unary { value, .. }
            | ExprKind::Brackets(value)
            | ExprKind::ToBig(value)
            | ExprKind::Convert(value)
            | ExprKind::Await(value) => self.expr(value),
            ExprKind::Binary { left, right, .. } => {
                self.expr(left);
                self.expr(right);
            }
            ExprKind::Either { question, yes, no } => {
                self.expr(question);
                self.expr(yes);
                self.expr(no);
            }
            ExprKind::Range { from, to, by } => {
                self.expr(from);
                self.expr(to);
                if let Some(by) = by {
                    self.expr(by);
                }
            }
            ExprKind::In { value, range } => {
                self.expr(value);
                self.expr(range);
            }
            ExprKind::Pick { subject, branches } => {
                self.expr(subject);
                branches.iter_mut().for_each(|b| self.expr(&mut b.value));
            }
            ExprKind::Choose { subject, cases, or } => {
                if let Some(subject) = subject {
                    self.expr(subject);
                }
                for c in cases {
                    c.tests.iter_mut().for_each(|t| self.expr(t));
                    self.expr(&mut c.then);
                }
                if let Some((_, v)) = or {
                    self.expr(v);
                }
            }
            ExprKind::List(items) => {
                for i in items {
                    if let Some(k) = &mut i.key {
                        self.expr(k);
                    }
                    self.expr(&mut i.value);
                }
            }
            ExprKind::Index { of, keys } => {
                self.expr(of);
                keys.iter_mut().for_each(|k| self.expr(k));
            }
            ExprKind::DataValue(fields) => fields.iter_mut().for_each(|(_, _, v)| self.expr(v)),
            ExprKind::Together { tasks, .. } => tasks.iter_mut().for_each(|t| self.expr(t)),
            ExprKind::Timer { seconds, body, .. } => {
                self.expr(seconds);
                self.block(body);
            }
            ExprKind::Tween(t) => self.tween(t),
            ExprKind::MethodValue { of, .. } => {
                if let Some(of) = of {
                    self.expr(of);
                }
            }
            ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Text(_)
            | ExprKind::Bool(_)
            | ExprKind::Nothing
            | ExprKind::Me
            | ExprKind::SelfWord
            | ExprKind::Held(_)
            | ExprKind::ModuleName(_)
            | ExprKind::StateOption { .. }
            | ExprKind::Library(_)
            | ExprKind::LibValue { .. }
            | ExprKind::Delta => {}
        }
    }
}
