//! `Kind`: a module's name as a value (decision 162). `method K get(Kind(Component) K)` takes
//! the name of a module that fits `Component`, and `K` then stands for that module's type in
//! the method's head and insides: a call written `other.get(Health)` gives a `Health`, one
//! given a kind kept in a variable the broad type, `Component`.
//!
//! Inside the method, a `K` is its own type: what every module `K` might name fits (its
//! fields and methods can be used), and it fits where that is asked for, but nothing else
//! fits a `K` except another `K`, `nothing`, or a value asked first with `is c like K?`. So
//! what a call gives back is always the module it named.

use std::rc::Rc;

use super::{Checker, Found};
use crate::ast::{Expr, ExprKind, MethodType, Param, Type};
use crate::mistake::Pos;

/// The values of a method's head that are kinds, by name, with what every module each names
/// fits: `K` and `Component` for `Kind(Component) K`.
pub(super) fn kinds_taken(params: &[Param]) -> Vec<(String, Option<Rc<str>>)> {
    params
        .iter()
        .filter_map(|p| match &p.ty {
            Type::Kind(bound) => Some((p.name.clone(), bound.clone())),
            _ => None,
        })
        .collect()
}

/// A type with every `K` (a [`Type::KindOf`]) in it replaced as `with` says, and any left over
/// by what every module it names fits: a `Component`, or for a plain `Kind`, a value that
/// could be any module, checked when it's put where a type is asked for.
pub(super) fn with_kinds(ty: &Type, with: &[(String, Type)]) -> Type {
    match ty {
        Type::KindOf(k) => match with.iter().find(|(n, _)| **n == *k.name) {
            Some((_, t)) => t.clone(),
            None => broad(&k.bound),
        },
        Type::Array(item) => Type::Array(Rc::new(with_kinds(item, with))),
        Type::Grid(item) => Type::Grid(Rc::new(with_kinds(item, with))),
        Type::Method(m) => Type::Method(Rc::new(MethodType {
            is_async: m.is_async,
            params: m.params.iter().map(|p| with_kinds(p, with)).collect(),
            names: m.names.clone(),
            gives: m.gives.as_ref().map(|g| with_kinds(g, with)),
        })),
        other => other.clone(),
    }
}

/// The type a module named by a kind of this bound is known to be: the bound itself, or for a
/// plain `Kind`, a value that could be any module.
fn broad(bound: &Option<Rc<str>>) -> Type {
    match bound {
        Some(b) => Type::Module(b.clone()),
        None => Type::Any,
    }
}

impl Checker<'_> {
    /// A method's head: the type it gives back and its values' types, where each `Kind K` it
    /// takes makes `K` a type.
    pub(super) fn head_types(&mut self, gives: &mut Option<(Type, Pos)>, params: &mut [Param]) {
        let mut kinds = kinds_taken(params);
        for (k, bound) in &mut kinds {
            if bound
                .as_ref()
                .is_some_and(|b| !self.modules.contains_key(&**b))
            {
                *bound = None;
            }
            if let Some(p) = params.iter().find(|p| p.name == *k) {
                self.kind_names.entry(k.clone()).or_insert(p.pos);
            }
        }
        let outer = std::mem::replace(&mut self.kind_params, kinds);
        if let Some((ty, at)) = gives {
            self.known_type(ty, *at);
        }
        for p in params.iter_mut() {
            self.known_type(&mut p.ty, p.ty_pos);
        }
        self.kind_params = outer;
    }

    /// The name in `Kind(Component)`: a module or an ability, not a single module.
    pub(super) fn kind_bound_known(&mut self, of: &str, pos: Pos) -> bool {
        let message = match self.modules.get(of) {
            Some(m) if m.single => format!(
                "`{of}` is a single module: there's only one, and nothing is built on it, so no \
                 kind of module fits it. Write the module or ability the kinds must fit, like \
                 `Kind({})`, or `Kind` for any module.",
                self.some_template()
                    .unwrap_or_else(|| "Component".to_string())
            ),
            Some(_) => return true,
            None if self.states.contains_key(of) || self.data.contains_key(of) => format!(
                "`{of}` isn't a module or an ability, and a `Kind` names a module. Write the \
                 module or ability every module it names must fit, like `Kind(Component)`, or \
                 `Kind` for any module."
            ),
            None => format!(
                "Veer doesn't know a module or ability called `{of}`. A `Kind`'s brackets hold \
                 the module or ability every module it names must fit, like `Kind(Component)`, \
                 or leave them out for any module: `Kind`."
            ),
        };
        self.mistakes.add(pos, message);
        false
    }

    /// A module made with `new`, by its name, for examples in mistakes: the first in the
    /// alphabet.
    pub(super) fn some_template(&self) -> Option<String> {
        let mut names: Vec<&String> = self
            .modules
            .iter()
            .filter(|(_, m)| !m.single && !m.ability)
            .map(|(n, _)| n)
            .collect();
        names.sort();
        names.first().map(|n| n.to_string())
    }

    /// A module that fits `bound`, for examples in mistakes.
    fn template_fitting(&self, bound: &Option<Rc<str>>) -> Option<String> {
        let mut names: Vec<&String> = self
            .modules
            .iter()
            .filter(|(n, m)| {
                !m.single && !m.ability && bound.as_ref().is_none_or(|b| self.fits_module(n, b))
            })
            .map(|(n, _)| n)
            .collect();
        names.sort();
        names.first().map(|n| n.to_string())
    }

    /// A module's name written where a `Kind` goes (`get(Health)`): the module, as a value.
    /// `None` when `name` isn't one a kind can name, after saying why.
    pub(super) fn kind_value(&mut self, e: &mut Expr, name: &str) -> (Type, bool) {
        let pos = e.pos;
        let message = match self.modules.get(name) {
            Some(m) if m.ability => {
                let example = self
                    .module_that_can(name)
                    .unwrap_or_else(|| "Crate".to_string());
                format!(
                    "`{name}` is an ability, and a `Kind` names a module, one that can be made \
                     with `new`. Give it a module that can `{name}`, like `{example}`. To take \
                     any module that can `{name}`, write `Kind({name})` in the method's head."
                )
            }
            Some(m) if m.single => format!(
                "`{name}` is a single module: there's only one, used by its name, so it isn't \
                 a kind of thing to look for. Use `{name}` itself where it's needed, or take \
                 out `single` to make it a template."
            ),
            Some(_) => {
                e.kind = ExprKind::KindValue(name.to_string());
                return (Type::Kind(Some(name.into())), false);
            }
            None => return (Type::Unknown, false),
        };
        self.mistakes.add(pos, message);
        (Type::Unknown, false)
    }

    /// Whether a value of type `has` fits where a `Kind(want)` goes, saying why not when it
    /// doesn't. `subject` names the place, as for any value.
    pub(super) fn fit_kind(&mut self, want: &Option<Rc<str>>, e: &Expr, subject: &str) {
        let s = crate::ast::shown(e);
        // A call's value (`K` in e.get( … )) is said as the method taking it: "`e.get` takes…".
        let method = subject
            .split_once("` in ")
            .and_then(|(_, call)| call.strip_suffix("( … )"))
            .map(str::to_string);
        let taker = match &method {
            Some(m) => format!("`{m}`"),
            None => subject.to_string(),
        };
        let message = match (&e.ty, want) {
            (Type::Kind(_), None) => return,
            (Type::Kind(Some(has)), Some(want)) if self.fits_module(has, want) => return,
            (Type::Kind(Some(has)), Some(want)) => {
                let shown_has = if matches!(e.kind, ExprKind::KindValue(_)) {
                    format!("`{has}`")
                } else {
                    format!("`{s}` (a `Kind({has})`)")
                };
                if self.is_ability(want) {
                    format!(
                        "{shown_has} can't `{want}`, so {taker} can't take it: it takes modules \
                         that can `{want}`. Give `{has}` the ability: \
                         `module {has} can {want} {{ … }}`."
                    )
                } else {
                    format!(
                        "{shown_has} isn't built on `{want}`, so {taker} can't take it: it takes \
                         modules built on `{want}`. Build `{has}` on it: \
                         `module {has} like {want} {{ … }}`."
                    )
                }
            }
            (Type::Kind(None), Some(want)) => format!(
                "{taker} takes modules that fit `{want}`, but `{s}` is a plain `Kind`, which \
                 could name any module. Keep it in a `Kind({want})` instead."
            ),
            (other, _) => {
                let example = self
                    .template_fitting(want)
                    .unwrap_or_else(|| "Health".to_string());
                let quotes = if matches!(other, Type::Text) {
                    ", with no quotes"
                } else {
                    ""
                };
                let written = match &method {
                    Some(m) => format!("{m}({example})"),
                    None => example,
                };
                format!(
                    "{taker} takes the name of a module, written as it is{quotes}: \
                     `{written}`. `{s}` is {}.",
                    other.plain()
                )
            }
        };
        self.mistakes.add(e.pos, message);
    }

    /// What a call's `K`s stand for, from the kinds given for them: the module named, when it's
    /// written out (`get(Health)`) or kept in a `Kind(Health)`, or else what every module the
    /// head's `Kind` names fits.
    pub(super) fn kinds_given(
        &self,
        params: &[(String, Type, Option<Expr>)],
        args: &[(usize, &Expr)],
    ) -> Vec<(String, Type)> {
        let mut out = Vec::new();
        for (slot, value) in args {
            let Some((name, Type::Kind(bound), _)) = params.get(*slot) else {
                continue;
            };
            let ty = match (&value.kind, &value.ty) {
                // Its own `K`, handed on inside a method taking it: still that `K`.
                (ExprKind::Name(n), Type::Kind(b))
                    if self.kind_params.iter().any(|(k, _)| k == n) =>
                {
                    Type::kind_of(n.as_str().into(), b.clone())
                }
                (_, Type::Kind(Some(has))) => Type::Module(has.clone()),
                (_, Type::Unknown) => Type::Unknown,
                _ => broad(bound),
            };
            out.push((name.clone(), ty));
        }
        out
    }

    /// What a value counts as after `is c like K?` says yes: a `K`, when `K` is a kind its
    /// method takes; what every module a kept kind names fits; or nothing more, for a plain
    /// `Kind` kept in a variable.
    pub(super) fn kind_narrowing(&self, kind: &str) -> Option<Type> {
        let Found::Var(var) = self.find(kind) else {
            return None;
        };
        let Type::Kind(bound) = &var.ty else {
            return None;
        };
        if let Some((_, b)) = self.kind_params.iter().rev().find(|(k, _)| k == kind) {
            return Some(Type::kind_of(kind.into(), b.clone()));
        }
        bound.as_ref().map(|b| Type::Module(b.clone()))
    }

    /// `is c like K?`, where `K` is a kind kept in a value: whether `c` is the module it names,
    /// or built on it. `None` when `module` isn't such a value.
    pub(super) fn like_kind(&mut self, value: &Expr, module: &str, pos: Pos) -> Option<Type> {
        let Found::Var(var) = self.find(module) else {
            return None;
        };
        let Type::Kind(bound) = &var.ty else {
            return None;
        };
        match &value.ty {
            Type::Module(_) | Type::KindOf(..) | Type::Unknown | Type::Any | Type::Nothing => {}
            other => {
                self.mistakes.add(
                    value.pos,
                    format!(
                        "`like` asks what a module really is, and `{}` is {}, not a module.",
                        crate::ast::shown(value),
                        other.plain()
                    ),
                );
            }
        }
        let _ = pos;
        // What the value counts as, when the question says yes.
        Some(if self.kind_params.iter().any(|(k, _)| k == module) {
            Type::kind_of(module.into(), bound.clone())
        } else {
            broad(bound)
        })
    }
}
