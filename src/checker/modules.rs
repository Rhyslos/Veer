//! Checking modules: what each one has (fields, its own state, methods, parts), `like`,
//! templates and one-of-a-kind modules, `new`, fields read and set with `.`, methods called
//! with `.`, `like` in questions, and `destroy`.

use std::collections::HashMap;
use std::rc::Rc;

use super::{Checker, Signature};
use crate::ast::{shown, Expr, ExprKind, MethodType, ModuleDef, Param, Program, Statement, Type};
use crate::mistake::Pos;

/// A module, as the checker knows it. Only what it says itself: what it gets from the module
/// it's built on is found by walking `like`.
pub(super) struct ModuleInfo {
    pub pos: Pos,
    pub assembly: bool,
    /// The module it's built on, once that's known to be one.
    pub like: Option<String>,
    /// Its fields, its own state among them (named `state`), in the order written.
    pub fields: Vec<FieldInfo>,
    pub methods: HashMap<String, Signature>,
    /// Its own events, by name.
    pub events: HashMap<String, super::events::EventInfo>,
    /// Methods that change its state, for a mistake to suggest one.
    pub state_changers: Vec<StateChanger>,
    /// How and where it's first made with `new` (or as a part), which makes it a template.
    pub made: Option<(Pos, String)>,
    /// Every place it's used by its name as a thing (`Game.addPoint()`), with how that use
    /// would be written on a module made with `new`, for the mistake if it's a template.
    pub by_name: Vec<(Pos, String)>,
}

#[derive(Clone)]
pub(super) struct FieldInfo {
    pub name: String,
    pub ty: Type,
    pub pos: Pos,
    pub lock: bool,
    /// A part of an assembly: made with it, and owned by it.
    pub part: bool,
    /// The module's own state, which only its own methods change.
    pub state: bool,
}

/// The field every module has, which the engine fills with the entity the module is put on
/// (section 18).
pub(super) const ENTITY: &str = "entity";

/// The `entity` field, as if written in a module's `has` at `pos`.
pub(super) fn entity_field(pos: Pos) -> FieldInfo {
    FieldInfo {
        name: ENTITY.to_string(),
        ty: Type::Entity,
        pos,
        lock: true,
        part: false,
        state: false,
    }
}

/// A method's head as a method type: `method int(int n)`.
pub(super) fn method_type(signature: &Signature) -> Type {
    Type::Method(Rc::new(MethodType {
        is_async: signature.is_async,
        params: signature.params.iter().map(|(_, t, _)| t.clone()).collect(),
        names: signature.params.iter().map(|(n, _, _)| n.clone()).collect(),
        gives: signature.gives.clone(),
    }))
}

impl Checker<'_> {
    /// Every module's name, and the module it's built on, before anything else is checked.
    pub(super) fn gather_module_names(&mut self, statements: &[Statement]) {
        for statement in statements {
            let Statement::Module(d) = statement else {
                continue;
            };
            let what = if d.assembly {
                "an assembly"
            } else {
                "a module"
            };
            if self.already_named(&d.name, d.name_pos, what) {
                continue;
            }
            self.modules.insert(
                d.name.clone(),
                ModuleInfo {
                    pos: d.name_pos,
                    assembly: d.assembly,
                    like: d.like.as_ref().map(|(name, _)| name.clone()),
                    fields: Vec::new(),
                    methods: HashMap::new(),
                    events: HashMap::new(),
                    state_changers: Vec::new(),
                    made: None,
                    by_name: Vec::new(),
                },
            );
        }
        for statement in statements {
            let Statement::Module(d) = statement else {
                continue;
            };
            let Some((parent, at)) = &d.like else {
                continue;
            };
            if !self.modules.contains_key(&d.name) {
                continue;
            }
            let message = if self.modules.contains_key(parent) {
                None
            } else if self.data.contains_key(parent) {
                Some(format!(
                    "`{parent}` is a data block, and `like` builds on a module. Build on a \
                     module, or give `{}` a field that holds {}: \
                     `has {{ {parent} kept: {}; }}`.",
                    d.name,
                    crate::ast::a(parent),
                    self.data_example(parent)
                ))
            } else if self.states.contains_key(parent) {
                Some(format!(
                    "`{parent}` is a state, and `like` builds on a module. Build on a module, \
                     or give `{}` a state of its own: `state: {parent}.…;` in its `has`.",
                    d.name
                ))
            } else {
                Some(
                    match self.modules.keys().find(|m| m.eq_ignore_ascii_case(parent)) {
                        Some(close) => format!(
                        "Veer doesn't know a module called `{parent}`. Capitals matter in names: \
                         did you mean `{close}`?"
                    ),
                        None => format!(
                            "Veer doesn't know a module called `{parent}` to build on. Make it: \
                         `module {parent} {{ … }}`, or check its spelling."
                        ),
                    },
                )
            };
            if let Some(message) = message {
                self.mistakes.add(*at, message);
                self.modules.get_mut(&d.name).unwrap().like = None;
            }
        }
        // A module can't be built on itself, however far round. Looked at in the order
        // written, so the same module is always the one pointed out.
        let names: Vec<String> = statements
            .iter()
            .filter_map(|s| match s {
                Statement::Module(d) if self.modules.contains_key(&d.name) => Some(d.name.clone()),
                _ => None,
            })
            .collect();
        for name in names {
            let mut seen = vec![name.clone()];
            let mut at = self.modules[&name].like.clone();
            while let Some(parent) = at {
                if parent == name {
                    let d = statements.iter().find_map(|s| match s {
                        Statement::Module(d) if d.name == name => d.like.clone(),
                        _ => None,
                    });
                    let pos = d.map_or(self.modules[&name].pos, |(_, p)| p);
                    self.mistakes.add(
                        pos,
                        format!(
                            "`{name}` is built on itself: {}. A module can't be built on itself; \
                             take out one of these `like`s.",
                            seen.join(" is like ") + " is like " + &name
                        ),
                    );
                    self.modules.get_mut(&name).unwrap().like = None;
                    break;
                }
                if seen.contains(&parent) {
                    break;
                }
                seen.push(parent.clone());
                at = self.modules.get(&parent).and_then(|m| m.like.clone());
            }
        }
    }

    /// What each module has: its fields' types, its own state, its methods' heads, its parts.
    /// The fields' starting values and the methods' insides are checked later, with the rest.
    pub(super) fn gather_module_insides(&mut self, statements: &mut [Statement]) {
        for statement in statements.iter_mut() {
            let Statement::Module(d) = statement else {
                continue;
            };
            if !self.modules.contains_key(&d.name) {
                continue;
            }
            let fields = self.module_fields(d);
            let mut methods = HashMap::new();
            let mut changers = Vec::new();
            for m in &mut d.methods {
                if let Some((ty, at)) = &mut m.gives {
                    self.known_type(ty, *at);
                }
                for p in &mut m.params {
                    self.known_type(&mut p.ty, p.ty_pos);
                }
                if let Some(first) = methods.get(&m.name).map(|s: &Signature| s.pos) {
                    self.mistakes.add(
                        m.name_pos,
                        format!(
                            "`{}` already has a method called `{}` (line {}). Give this one \
                             another name.",
                            d.name, m.name, first.line
                        ),
                    );
                    continue;
                }
                if m.name == ENTITY {
                    self.mistakes.add(
                        m.name_pos,
                        format!(
                            "Every module already has `entity`: the engine fills it with the entity the module is put on, so a method can't be called that. Give it another name, like `{}Entity`.",
                            d.name[..1].to_lowercase() + &d.name[1..]
                        ),
                    );
                    continue;
                }
                if let Some(f) = fields.iter().find(|f| f.name == m.name) {
                    self.mistakes.add(
                        m.name_pos,
                        format!(
                            "`{}` already has a field called `{}` (line {}). A name means one \
                             thing at a time, so give the method another name.",
                            d.name, m.name, f.pos.line
                        ),
                    );
                    continue;
                }
                self.defaults(&mut m.params);
                if changes_state(&m.body.statements) {
                    let mut sets = Vec::new();
                    options_set(&m.body.statements, &mut sets);
                    changers.push(StateChanger {
                        name: m.name.clone(),
                        sets,
                        needs_values: m.params.iter().any(|p| p.default.is_none()),
                    });
                }
                methods.insert(m.name.clone(), signature_of(m));
            }
            let info = self.modules.get_mut(&d.name).unwrap();
            info.fields = fields;
            info.methods = methods;
            info.state_changers = changers;
        }
        self.check_building_on(statements);
        self.check_parts(statements);
    }

    /// A module's fields from its `has`, with their types worked out.
    fn module_fields(&mut self, d: &mut ModuleDef) -> Vec<FieldInfo> {
        let mut fields: Vec<FieldInfo> = Vec::new();
        let Some(has) = &mut d.has else {
            return fields;
        };
        for f in &mut has.fields {
            self.known_type(&mut f.ty, f.ty_pos);
            if f.name == ENTITY {
                self.mistakes.add(
                    f.name_pos,
                    format!(
                        "Every module already has `entity`: the engine fills it with the entity the module is put on, so `{}` can't make one of its own. Give this field another name, like `{}`.",
                        d.name,
                        entity_other_name(&f.ty)
                    ),
                );
                continue;
            }
            if let Some(first) = fields.iter().find(|g| g.name == f.name) {
                self.mistakes.add(
                    f.name_pos,
                    format!(
                        "`{}` already has a field called `{}` (line {}). Give this one another \
                         name.",
                        d.name, f.name, first.pos.line
                    ),
                );
                continue;
            }
            let part = f.value.is_none();
            if part {
                let module = matches!(f.ty, Type::Module(_));
                let message = if !module {
                    Some(format!(
                        "`{}` needs a value to start with: `{} {}: …;`. For no value yet, write \
                         `{} {}: nothing;`.",
                        f.name,
                        f.ty.word(),
                        f.name,
                        f.ty.word(),
                        f.name
                    ))
                } else if !d.assembly {
                    Some(format!(
                        "`{}` has no value, which makes it a part, and only an assembly has \
                         parts. Write `assembly {}` instead of `module {}`, or give it a value: \
                         `{} {}: nothing;`.",
                        f.name,
                        d.name,
                        d.name,
                        f.ty.word(),
                        f.name
                    ))
                } else if f.lock {
                    Some(format!(
                        "A part is made with its assembly and never replaced, so it needs no \
                         `lock`: write `{} {};`.",
                        f.ty.word(),
                        f.name
                    ))
                } else {
                    None
                };
                if let Some(message) = message {
                    self.mistakes.add(f.name_pos, message);
                    continue;
                }
            }
            fields.push(FieldInfo {
                name: f.name.clone(),
                ty: f.ty.clone(),
                pos: f.name_pos,
                lock: f.lock,
                part,
                state: false,
            });
        }
        if let Some((at, value)) = &mut has.state {
            self.expr(value, None);
            match &value.ty {
                Type::State(_) => fields.push(FieldInfo {
                    name: "state".to_string(),
                    ty: value.ty.clone(),
                    pos: *at,
                    lock: false,
                    part: false,
                    state: true,
                }),
                Type::Unknown => {}
                other => {
                    let example = self
                        .states
                        .keys()
                        .min()
                        .map_or("DoorState.Locked".to_string(), |s| self.first_option(s));
                    self.mistakes.add(
                        *at,
                        format!(
                            "A module's own state starts as one of a state's options, and `{}` \
                             is {}. Write the option it starts in: `state: {example};`.",
                            shown(value),
                            other.plain()
                        ),
                    );
                }
            }
        }
        fields
    }

    /// With `like`: what a module says itself must fit with what it builds on.
    fn check_building_on(&mut self, statements: &[Statement]) {
        for statement in statements {
            let Statement::Module(d) = statement else {
                continue;
            };
            let Some(parent) = self.modules.get(&d.name).and_then(|m| m.like.clone()) else {
                continue;
            };
            let own = &self.modules[&d.name];
            let mut problems: Vec<(Pos, String)> = Vec::new();
            for f in &own.fields {
                if let Some(theirs) = self.field_of(&parent, &f.name) {
                    let what = if f.state {
                        "state".to_string()
                    } else {
                        format!("`{}`", f.name)
                    };
                    if theirs.part {
                        problems.push((
                            f.pos,
                            format!(
                                "`{}` already has the part `{}` from `{parent}`, made with it. \
                                 Take this field out, or give it another name.",
                                d.name, f.name
                            ),
                        ));
                    } else if f.part {
                        problems.push((
                            f.pos,
                            format!(
                                "`{}` already has {what} from `{parent}`, so it can't be a part \
                                 here. Give it another name.",
                                d.name
                            ),
                        ));
                    } else if theirs.ty != f.ty {
                        problems.push((
                            f.pos,
                            format!(
                                "`{}` already has {what} from `{parent}`, where it's {}. Giving \
                                 it a new starting value is fine, but it stays {}: \
                                 change its type back, or give it another name.",
                                d.name,
                                theirs.ty.plain(),
                                theirs.ty.plain()
                            ),
                        ));
                    }
                } else if let Some(m) = self.method_of(&parent, &f.name) {
                    problems.push((
                        f.pos,
                        format!(
                            "`{}` already has a method called `{}` from `{parent}` (line {}). A \
                             name means one thing at a time, so give the field another name.",
                            d.name, f.name, m.pos.line
                        ),
                    ));
                }
            }
            let mut methods: Vec<(&String, &Signature)> = own.methods.iter().collect();
            methods.sort_by_key(|(_, sig)| sig.pos);
            for (name, sig) in methods {
                if let Some(theirs) = self.method_of(&parent, name) {
                    if !same_head(sig, &theirs) {
                        problems.push((
                            sig.pos,
                            format!(
                                "`{name}` replaces `{parent}`'s `{name}`, so it takes the same \
                                 values and gives back the same type: write its head as \
                                 `{}` (line {}). {} must fit anywhere {} is \
                                 asked for.",
                                head(name, &theirs),
                                theirs.pos.line,
                                crate::ast::capital_a(&d.name),
                                crate::ast::a(&parent)
                            ),
                        ));
                    }
                } else if let Some(f) = self.field_of(&parent, name) {
                    problems.push((
                        sig.pos,
                        format!(
                            "`{}` already has a field called `{name}` from `{parent}` (line {}). \
                             A name means one thing at a time, so give the method another name.",
                            d.name, f.pos.line
                        ),
                    ));
                }
            }
            for (pos, message) in problems {
                self.mistakes.add(pos, message);
            }
        }
    }

    /// Parts make their modules templates, and an assembly can't be a part of itself.
    fn check_parts(&mut self, statements: &[Statement]) {
        let names: Vec<String> = self.modules.keys().cloned().collect();
        for name in &names {
            for f in self.all_fields(name) {
                if !f.part {
                    continue;
                }
                let Type::Module(part) = &f.ty else { continue };
                if let Some(m) = self.modules.get_mut(&**part) {
                    if m.made.is_none() || m.made.as_ref().is_some_and(|(p, _)| *p > f.pos) {
                        m.made = Some((f.pos, format!("it's a part of `{name}`")));
                    }
                }
            }
        }
        // A loop is pointed out once, at the part that starts it in the first module written.
        let mut looped: Vec<String> = Vec::new();
        for statement in statements {
            let Statement::Module(d) = statement else {
                continue;
            };
            if !self.modules.contains_key(&d.name) || looped.contains(&d.name) {
                continue;
            }
            for f in self.all_fields(&d.name) {
                let Type::Module(part) = &f.ty else { continue };
                if !f.part {
                    continue;
                }
                let mut path = vec![d.name.clone(), part.to_string()];
                if !self.makes(part, &d.name, &mut path) {
                    continue;
                }
                let mut said = a_or_an(&path[0]);
                for (i, m) in path.iter().enumerate().skip(1) {
                    let joiner = if i == 1 { " makes " } else { ", which makes " };
                    said.push_str(joiner);
                    said.push_str(&a_or_an(m));
                }
                self.mistakes.add(
                    f.pos,
                    format!(
                        "`{}` would be made inside itself for ever: {said}, and so on. Make a \
                         part on the way a field with a value, like `{} {}: nothing;`, so it \
                         points at one instead of making one.",
                        d.name, part, f.name
                    ),
                );
                looped.extend(path);
                break;
            }
        }
    }

    /// Whether making a `from` makes a `target` too, through parts, however deep. `path` is
    /// filled in with the modules on the way.
    fn makes(&self, from: &str, target: &str, path: &mut Vec<String>) -> bool {
        if from == target {
            return true;
        }
        for f in self.all_fields(from) {
            let Type::Module(part) = &f.ty else { continue };
            if !f.part || (path[1..].iter().any(|p| **p == **part) && **part != *target) {
                continue;
            }
            path.push(part.to_string());
            if self.makes(part, target, path) {
                return true;
            }
            path.pop();
        }
        false
    }

    /// The module and every module it's built on, nearest first.
    pub(super) fn chain(&self, name: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut at = Some(name.to_string());
        while let Some(n) = at {
            if out.contains(&n) {
                break;
            }
            at = self.modules.get(&n).and_then(|m| m.like.clone());
            out.push(n);
        }
        out
    }

    /// Whether `child` is `parent`, or built on it.
    pub(super) fn is_like(&self, child: &str, parent: &str) -> bool {
        self.chain(child).iter().any(|m| m == parent)
    }

    /// A field a module has, its own or from the modules it's built on.
    pub(super) fn field_of(&self, module: &str, name: &str) -> Option<FieldInfo> {
        if name == ENTITY {
            // Every module has `entity`, which the engine fills with the entity it's put on.
            return self.modules.get(module).map(|m| entity_field(m.pos));
        }
        self.chain(module).iter().find_map(|m| {
            self.modules
                .get(m)?
                .fields
                .iter()
                .find(|f| f.name == name)
                .cloned()
        })
    }

    /// Every field a module has, the ones it's built on first.
    pub(super) fn all_fields(&self, module: &str) -> Vec<FieldInfo> {
        let mut out: Vec<FieldInfo> = Vec::new();
        for m in self.chain(module).iter().rev() {
            for f in self
                .modules
                .get(m)
                .map(|i| i.fields.clone())
                .unwrap_or_default()
            {
                out.retain(|g| g.name != f.name);
                out.push(f);
            }
        }
        out
    }

    /// A method a module has, its own or from the modules it's built on.
    pub(super) fn method_of(&self, module: &str, name: &str) -> Option<Signature> {
        self.chain(module)
            .iter()
            .find_map(|m| self.modules.get(m)?.methods.get(name).cloned())
    }

    /// What a module has, in words, for mistakes: "Its fields are `hp`; its methods `bark`."
    fn members_in_words(&self, module: &str) -> String {
        let fields: Vec<String> = self
            .all_fields(module)
            .iter()
            .filter(|f| !f.state)
            .map(|f| f.name.clone())
            .collect();
        let mut methods: Vec<String> = Vec::new();
        for m in self.chain(module) {
            if let Some(info) = self.modules.get(&m) {
                let mut own: Vec<&String> = info.methods.keys().collect();
                own.sort();
                for name in own {
                    if !methods.contains(name) {
                        methods.push(name.clone());
                    }
                }
            }
        }
        let list = |items: &[String]| {
            let quoted: Vec<String> = items.iter().map(|i| format!("`{i}`")).collect();
            match quoted.as_slice() {
                [] => String::new(),
                [one] => one.clone(),
                [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
            }
        };
        let fields_are = if fields.len() == 1 {
            "Its field is"
        } else {
            "Its fields are"
        };
        let methods_are = if methods.len() == 1 {
            "its method is"
        } else {
            "its methods are"
        };
        match (fields.is_empty(), methods.is_empty()) {
            (true, true) => "It has no fields or methods yet.".to_string(),
            (false, true) => format!("{fields_are} {}.", list(&fields)),
            (true, false) => format!("{} {}.", capital(methods_are), list(&methods)),
            (false, false) => format!(
                "{fields_are} {}, and {methods_are} {}.",
                list(&fields),
                list(&methods)
            ),
        }
    }

    /// The mistake for a field or method a module doesn't have.
    pub(super) fn no_such_member(&self, module: &str, name: &str, call: bool) -> String {
        let what = if call { "method" } else { "field or method" };
        let close = self
            .all_fields(module)
            .into_iter()
            .map(|f| f.name)
            .chain(self.chain(module).iter().flat_map(|m| {
                self.modules
                    .get(m)
                    .map(|i| i.methods.keys().cloned().collect::<Vec<_>>())
                    .unwrap_or_default()
            }))
            .find(|known| known.eq_ignore_ascii_case(name) && known != name);
        match close {
            Some(close) => format!(
                "A `{module}` has no {what} called `{name}`. Capitals matter in names: did you \
                 mean `{close}`?"
            ),
            None => format!(
                "A `{module}` has no {what} called `{name}`. {} To add one, write it in \
                 `{} {module}`.",
                self.members_in_words(module),
                self.kind_word(module)
            ),
        }
    }

    /// `module` or `assembly`, as the module was written.
    fn kind_word(&self, module: &str) -> &'static str {
        match self.modules.get(module) {
            Some(m) if m.assembly => "assembly",
            _ => "module",
        }
    }

    /// The module a value is, when it's one.
    fn module_of(ty: &Type) -> Option<String> {
        match ty {
            Type::Module(m) => Some(m.to_string()),
            _ => None,
        }
    }

    /// `of.name` without brackets, where `of` is a module: a field, its state, or a method kept
    /// as a value. `None` when `of` isn't a module.
    pub(super) fn module_field(
        &mut self,
        e: &mut Expr,
        name: &str,
        name_pos: Pos,
    ) -> Option<(Type, bool)> {
        let ExprKind::Field { of, .. } = &mut e.kind else {
            return None;
        };
        let module = Self::module_of(&of.ty)?;
        self.by_name_example(of, &format!(".{name}"));
        if matches!(of.kind, ExprKind::Me) {
            self.member_clash(name, name_pos);
        }
        if let Some(f) = self.field_of(&module, name) {
            let of = std::mem::replace(of, Box::new(Expr::new(ExprKind::Me, e.pos)));
            e.kind = ExprKind::FieldOf {
                of,
                name: name.to_string(),
            };
            return Some((f.ty, true));
        }
        if let Some(sig) = self.method_of(&module, name) {
            let of = std::mem::replace(of, Box::new(Expr::new(ExprKind::Me, e.pos)));
            e.kind = ExprKind::MethodValue {
                of: Some(of),
                name: name.to_string(),
            };
            return Some((method_type(&sig), false));
        }
        let message = if name == "state" {
            format!(
                "A `{module}` has no state of its own. To give it one, write `state: …;` in its \
                 `has`, with the option it starts in."
            )
        } else {
            self.no_such_member(&module, name, false)
        };
        self.mistakes.add(name_pos, message);
        Some((Type::Unknown, true))
    }

    /// For a module used by its name, how the same use is written on one made with `new`.
    fn by_name_example(&mut self, of: &Expr, rest: &str) {
        if let ExprKind::ModuleName(module) = &of.kind {
            if let Some(info) = self.modules.get_mut(module) {
                if let Some(last) = info.by_name.iter_mut().rfind(|(p, _)| *p == of.pos) {
                    last.1 = rest.to_string();
                }
            }
        }
    }

    /// `of.name( … )` where `of` is a module: one of its methods, or a field holding a method.
    /// Gives `None` when `of` isn't a module, so it's a tool.
    pub(super) fn module_call(&mut self, e: &mut Expr, as_value: bool) -> Option<(Type, bool)> {
        let pos = e.pos;
        let ExprKind::Tool { of, name, args } = &mut e.kind else {
            return None;
        };
        let module = Self::module_of(&of.ty)?;
        let name = name.clone();
        self.by_name_example(of, &format!(".{name}()"));
        let shown_name = format!("{}.{name}", shown(of));
        let mut args = std::mem::take(args);
        let mut written_order = Vec::new();
        let mut alongside = false;
        let (result, field) = if let Some(sig) = self.method_of(&module, &name) {
            let r = self.place_args(
                pos,
                &shown_name,
                &sig,
                &mut args,
                &mut written_order,
                as_value && !sig.is_async,
            );
            if sig.is_async {
                alongside = true;
                ((Type::Task, false), false)
            } else {
                (r, false)
            }
        } else if let Some(f) = self.field_of(&module, &name) {
            if let Type::Method(mt) = &f.ty {
                if mt.is_async {
                    self.value_args(pos, &shown_name, mt, &mut args, false);
                    alongside = true;
                    ((Type::Task, false), true)
                } else {
                    let r = self.value_args(pos, &shown_name, mt, &mut args, as_value);
                    (r, true)
                }
            } else {
                for arg in args.iter_mut() {
                    self.expr(&mut arg.value, None);
                }
                self.mistakes.add(
                    pos,
                    format!(
                        "`{shown_name}` is a field, not a method, so it can't be called with \
                         `( )`. To use its value, write it without brackets: `{shown_name}`."
                    ),
                );
                ((Type::Unknown, true), false)
            }
        } else {
            for arg in args.iter_mut() {
                self.expr(&mut arg.value, None);
            }
            let message = self.no_such_member(&module, &name, true);
            self.mistakes.add(pos, message);
            ((Type::Unknown, true), false)
        };
        let of = std::mem::replace(of, Box::new(Expr::new(ExprKind::Me, pos)));
        e.kind = ExprKind::ModuleCall {
            of,
            name,
            args,
            written_order,
            field,
            alongside,
        };
        Some(result)
    }

    /// `new Dog { name: "Bo" }`
    pub(super) fn new_module(&mut self, e: &mut Expr) -> (Type, bool) {
        let ExprKind::New {
            module,
            module_pos,
            fields,
        } = &mut e.kind
        else {
            unreachable!("new_module() is only given `new`");
        };
        let (module, module_pos) = (module.clone(), *module_pos);
        if !self.modules.contains_key(&module) {
            let message = if self.states.contains_key(&module) {
                format!(
                    "`{module}` is a state, and `new` makes modules. A state's options are \
                     written with a `.`: `{}`.",
                    self.first_option(&module)
                )
            } else if self.data.contains_key(&module) {
                format!(
                    "`{module}` is a data block, and `new` makes modules. A data block's values \
                     are written in braces, without `new`: `{module} kept: {};`.",
                    self.data_example(&module)
                )
            } else {
                match self
                    .modules
                    .keys()
                    .find(|m| m.eq_ignore_ascii_case(&module))
                {
                    Some(close) => format!(
                        "Veer doesn't know a module called `{module}`. Capitals matter in names: \
                         did you mean `{close}`?"
                    ),
                    None => format!(
                        "Veer doesn't know a module called `{module}`. Make it, with its fields: \
                         `module {module} {{ has {{ … }} }}`."
                    ),
                }
            };
            self.mistakes.add(module_pos, message);
            for (_, _, value) in fields.iter_mut() {
                self.expr(value, None);
            }
            return (Type::Unknown, false);
        }
        let info = self.modules.get_mut(&module).unwrap();
        if info.made.as_ref().is_none_or(|(p, _)| *p > e.pos) {
            info.made = Some((e.pos, format!("`new {module}` makes one")));
        }
        let mut seen: Vec<(String, Pos)> = Vec::new();
        for (name, at, value) in fields.iter_mut() {
            let field = self.field_of(&module, name);
            let expect = field.as_ref().map(|f| f.ty.clone());
            self.expr(value, expect);
            self.not_a_range(value);
            let message = match &field {
                _ if seen.iter().any(|(n, _)| n == name) => Some(format!(
                    "`{name}` is set twice in this `new {module} {{ … }}`. Set each field once."
                )),
                None if name == "state" => Some(format!(
                    "A `{module}` has no state of its own to set; and a module always starts \
                     in the state its `has` gives it."
                )),
                None => Some(
                    self.no_such_member(&module, name, false)
                        .replace("field or method", "field"),
                ),
                Some(f) if f.state => {
                    let fix = match self.state_fix(&module, value) {
                        StateFix::Call(method) => format!(
                            "after making it, call its `{method}()`, which changes it to `{}`",
                            shown(value)
                        ),
                        StateFix::Write { method, call } => format!(
                            "give `{module}` a method that changes it, `{method}`, and call \
                             `{call}` after making it"
                        ),
                    };
                    Some(format!(
                        "A module starts in the state its `has` gives it, and only its own \
                         methods change it. Leave out `state: {}` here: {fix}.",
                        shown(value)
                    ))
                }
                Some(f) if f.part => Some(format!(
                    "`{name}` is a part of `{module}`, made along with it, so `new` doesn't give \
                     it. Leave it out: each new `{module}` comes with its own `{name}`."
                )),
                Some(f) => {
                    let ty = f.ty.clone();
                    self.fit(&ty, value, &format!("`{name}`"));
                    None
                }
            };
            if let Some(message) = message {
                self.mistakes.add(*at, message);
            }
            seen.push((name.clone(), *at));
        }
        (Type::Module(module.as_str().into()), false)
    }

    /// How to change `module`'s state to `value` from outside it, for a mistake: the method
    /// of its own that already does it, or one to write.
    pub(super) fn state_fix(&self, module: &str, value: &Expr) -> StateFix {
        let wanted = shown(value);
        let option = match &value.kind {
            ExprKind::StateOption { path, .. } => Some(path.rsplit('.').next().unwrap_or(path)),
            _ => None,
        };
        let changers = || {
            self.chain(module)
                .into_iter()
                .filter_map(|m| self.modules.get(&m))
                .flat_map(|info| info.state_changers.iter())
                .collect::<Vec<_>>()
        };
        if option.is_some() {
            if let Some(c) = changers()
                .into_iter()
                .find(|c| !c.needs_values && c.sets.contains(&wanted))
            {
                return StateFix::Call(c.name.clone());
            }
        }
        let state = match &value.ty {
            Type::State(state) => state.to_string(),
            _ => self
                .field_of(module, "state")
                .map(|f| f.ty.word())
                .unwrap_or_default(),
        };
        match option {
            Some(option) => {
                let mut chars = option.chars();
                let lower: String = chars
                    .next()
                    .map(|c| c.to_lowercase().chain(chars).collect())
                    .unwrap_or_default();
                let free = |name: &str| {
                    !crate::words::is_veer_word(name)
                        && !self
                            .chain(module)
                            .iter()
                            .filter_map(|m| self.modules.get(m))
                            .any(|m| {
                                m.methods.contains_key(name)
                                    || m.fields.iter().any(|f| f.name == name)
                            })
                };
                let name = if free(&lower) {
                    lower
                } else {
                    let mut n = format!("changeTo{option}");
                    let mut i = 2;
                    while !free(&n) {
                        n = format!("changeTo{option}{i}");
                        i += 1;
                    }
                    n
                };
                StateFix::Write {
                    method: format!("method {name}() {{ state: {wanted}; }}"),
                    call: format!("{name}()"),
                }
            }
            None => StateFix::Write {
                method: format!("method changeTo({state} next) {{ state: next; }}"),
                call: format!("changeTo({wanted})"),
            },
        }
    }

    /// `hero like Wizard`
    pub(super) fn like(&mut self, e: &mut Expr) -> (Type, bool) {
        let ExprKind::Like {
            value,
            module,
            module_pos,
        } = &mut e.kind
        else {
            unreachable!("like() is only given `like`");
        };
        self.expr(value, None);
        if !self.modules.contains_key(module.as_str()) {
            let message = if self.states.contains_key(module.as_str()) {
                format!(
                    "`{module}` is a state, and `like` asks about modules. To ask about an \
                     option, write `{} in {}`.",
                    shown(value),
                    self.first_option(module)
                )
            } else if self.data.contains_key(module.as_str()) {
                format!(
                    "`{module}` is a data block, and `like` asks about modules. A data block's \
                     type is known before running; to compare its values, use `==`: \
                     `{} == {}`.",
                    shown(value),
                    self.data_example(module)
                )
            } else {
                format!(
                    "Veer doesn't know a module called `{module}`. `like` asks what a module \
                     really is: `is hero like Wizard? then {{ … }}`."
                )
            };
            self.mistakes.add(*module_pos, message);
            return (Type::Bool, false);
        }
        match &value.ty {
            Type::Module(has) => {
                if !self.is_like(module, has) && !self.is_like(has, module) {
                    self.mistakes.add(
                        value.pos,
                        format!(
                            "`{}` is {}, and {} can never be {}: neither \
                             is built on the other. Ask about a module built on `{has}`, or \
                             build `{module}` on it: `module {module} like {has}`.",
                            shown(value),
                            crate::ast::a(has),
                            crate::ast::a(has),
                            crate::ast::a(module)
                        ),
                    );
                }
            }
            Type::Unknown => {}
            other => {
                self.mistakes.add(
                    value.pos,
                    format!(
                        "`like` asks what a module really is, and `{}` is {}. Ask it about a \
                         module: `is hero like {module}? then {{ … }}`.",
                        shown(value),
                        other.plain()
                    ),
                );
            }
        }
        (Type::Bool, false)
    }

    /// `destroy goblin;`
    pub(super) fn destroy(&mut self, value: &mut Expr) {
        self.expr(value, None);
        match &value.ty {
            Type::Module(_) | Type::Unknown => {}
            Type::Nothing => self.mistakes.add(
                value.pos,
                "`destroy` removes a module from the game, and `nothing` isn't one. Name the \
                 module to remove, like `destroy goblin;`.",
            ),
            other => {
                let s = shown(value);
                let fix = match value.kind {
                    ExprKind::Name(_) | ExprKind::FieldOf { .. } => {
                        format!("To empty `{s}`, give it `nothing`: `{s}: nothing;`.")
                    }
                    _ => "Name the module to remove, like `destroy goblin;`.".to_string(),
                };
                self.mistakes.add(
                    value.pos,
                    format!(
                        "`destroy` removes a module from the game, and `{s}` is {}. {fix}",
                        other.plain()
                    ),
                );
            }
        }
    }

    /// A module at the top of the file: its fields' starting values and its methods' insides.
    pub(super) fn module_statement(&mut self, d: &mut ModuleDef) {
        if !self.scopes.is_empty() || self.method.is_some() {
            self.mistakes.add(
                d.pos,
                format!(
                    "A module is written at the top of the file, not inside a block or method: \
                     move `module {} {{ … }}` out to the top.",
                    d.name
                ),
            );
            return;
        }
        if !self.modules.contains_key(&d.name) {
            return;
        }
        let outer = self.module.replace(d.name.clone());
        if let Some(has) = &mut d.has {
            // Starting values are worked out in order as each one is made, like a method's
            // code: they can use what's at the top of the file, and the fields above them.
            let outer_method = self
                .method
                .replace(("a field's starting value".to_string(), None));
            let outer_place = std::mem::replace(&mut self.place, super::time::Place::Init);
            for f in &mut has.fields {
                let Some(value) = &mut f.value else { continue };
                self.expr(value, Some(f.ty.clone()));
                self.not_a_range(value);
                let ty = f.ty.clone();
                self.fit(&ty, value, &format!("`{}`", f.name));
            }
            self.place = outer_place;
            self.method = outer_method;
        }
        if let Some((_, body)) = &mut d.init {
            self.code_block("init", super::time::Place::Init, body);
        }
        for m in &mut d.methods {
            self.method(m);
        }
        self.module_reactions(d);
        self.module = outer;
    }

    /// A module's own code uses `entity`, so it's one the engine puts on entities, and that
    /// makes it a template (decision 112), even if the code never says `new` for it.
    pub(super) fn uses_entity(&mut self, pos: Pos) {
        let Some(module) = self.module.clone() else {
            return;
        };
        if let Some(info) = self.modules.get_mut(&module) {
            if info.made.as_ref().is_none_or(|(p, _)| *p > pos) {
                info.made = Some((
                    pos,
                    "it uses `entity` and the engine puts it on entities".to_string(),
                ));
            }
        }
    }

    /// Inside a module's methods, a name that's both one of its fields or methods and
    /// something at the top of the file would mean both: a mistake where it's used.
    pub(super) fn member_clash(&mut self, name: &str, pos: Pos) {
        let Some(module) = self.module.clone() else {
            return;
        };
        let Some((what, at)) = self.member(name) else {
            return;
        };
        if let Some((top, top_at)) = self.named_at_top(name) {
            let what = what.trim_start_matches("a ");
            self.mistakes.add(
                pos,
                format!(
                    "Inside `{module}`'s methods, `{name}` could mean its {what} (line {}) or \
                     {top} at the top of the file (line {}). Give one of them another name.",
                    at.line, top_at.line
                ),
            );
        }
    }

    /// After everything is checked: a template used by its name is a mistake at every use, and
    /// each module learns whether it's one-of-a-kind, for the Luau writer.
    pub(super) fn finish_modules(&mut self, program: &mut Program) {
        let mut found = Vec::new();
        for (name, info) in &self.modules {
            let Some((made_at, how)) = &info.made else {
                continue;
            };
            for (pos, rest) in &info.by_name {
                let lower = name[..1].to_lowercase() + &name[1..];
                let example = if rest.is_empty() {
                    format!("`{name} {lower}: new {name};`")
                } else {
                    format!("`{name} {lower}: new {name};`, then `{lower}{rest}`")
                };
                found.push((
                    *pos,
                    format!(
                        "`{name}` is a template, since {how} (line {}), so it can't be used by \
                         its name. Make one and use that: {example}.",
                        made_at.line
                    ),
                ));
            }
        }
        found.sort();
        for (pos, message) in found {
            self.mistakes.add(pos, message);
        }
        for statement in &mut program.statements {
            if let Statement::Module(d) = statement {
                d.one_of_a_kind = self.modules.get(&d.name).is_some_and(|m| m.made.is_none());
            }
        }
    }
}

/// Another name for a field someone tried to call `entity`, from its type: `target` for a
/// module, `thing` otherwise.
fn entity_other_name(ty: &Type) -> String {
    match ty {
        Type::Module(m) => m[..1].to_lowercase() + &m[1..],
        _ => "thing".to_string(),
    }
}

/// A module's name with "a" or "an" in front: "a `Tree`", "an `Egg`".
fn a_or_an(name: &str) -> String {
    let an = name.starts_with(|c: char| "AEIOUaeiou".contains(c));
    format!("{} `{name}`", if an { "an" } else { "a" })
}

/// A text with a capital first letter.
fn capital(text: &str) -> String {
    let mut letters = text.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

/// A method's head, for the checker.
pub(super) fn signature_of(m: &crate::ast::Method) -> Signature {
    Signature {
        pos: m.name_pos,
        gives: m.gives.as_ref().map(|(ty, _)| ty.clone()),
        params: m
            .params
            .iter()
            .map(|p| (p.name.clone(), p.ty.clone(), p.default.clone()))
            .collect(),
        is_async: m.is_async,
    }
}

/// Whether two methods take the same values (names, types and defaults) and give back the
/// same type, so one can replace the other.
fn same_head(a: &Signature, b: &Signature) -> bool {
    a.is_async == b.is_async
        && a.gives == b.gives
        && a.params.len() == b.params.len()
        && a.params.iter().zip(&b.params).all(|(x, y)| {
            x.0 == y.0 && x.1 == y.1 && x.2.as_ref().map(shown) == y.2.as_ref().map(shown)
        })
}

/// A method's head as written: `method int hit(int damage: 1)`.
fn head(name: &str, s: &Signature) -> String {
    let params: Vec<String> = s
        .params
        .iter()
        .map(|(n, t, d)| match d {
            Some(d) => format!("{} {n}: {}", t.word(), shown(d)),
            None => format!("{} {n}", t.word()),
        })
        .collect();
    let mark = if s.is_async { "async " } else { "" };
    match &s.gives {
        Some(t) => format!("{mark}method {} {name}({})", t.word(), params.join(", ")),
        None => format!("{mark}method {name}({})", params.join(", ")),
    }
}

/// Whether statements change the module's own state anywhere (`state: …;`).
fn changes_state(statements: &[Statement]) -> bool {
    statements.iter().any(|s| match s {
        Statement::Set { name, .. } => name == "state",
        Statement::Question {
            asks, otherwise, ..
        } => {
            asks.iter().any(|(_, b)| changes_state(&b.statements))
                || otherwise
                    .as_ref()
                    .is_some_and(|b| changes_state(&b.statements))
        }
        Statement::Loop { body, .. } => changes_state(&body.statements),
        Statement::Check { whens, .. } => whens.iter().any(|w| changes_state(&w.body.statements)),
        _ => false,
    })
}

/// Every option a method's statements set its own state to, as written: `DoorState.Open`.
fn options_set(statements: &[Statement], sets: &mut Vec<String>) {
    for s in statements {
        match s {
            Statement::Set { name, value, .. } if name == "state" => sets.push(shown(value)),
            Statement::Question {
                asks, otherwise, ..
            } => {
                for (_, b) in asks {
                    options_set(&b.statements, sets);
                }
                if let Some(b) = otherwise {
                    options_set(&b.statements, sets);
                }
            }
            Statement::Loop { body, .. } => options_set(&body.statements, sets),
            Statement::Check { whens, .. } => {
                for w in whens {
                    options_set(&w.body.statements, sets);
                }
            }
            _ => {}
        }
    }
}

/// A method that changes its module's state.
pub struct StateChanger {
    pub name: String,
    /// The options it sets the state to, as written: `DoorState.Open`.
    pub sets: Vec<String>,
    /// Whether a call must give it values, having some without a default.
    pub needs_values: bool,
}

/// How a mistake suggests changing a module's state from outside it.
pub(super) enum StateFix {
    /// Call this method of its own, which already changes it to that option.
    Call(String),
    /// Write this method in the module, then call it like this.
    Write { method: String, call: String },
}

/// A block made on the spot's values, as variables inside it.
pub(super) fn block_vars(params: &[Param]) -> Vec<(String, super::Var)> {
    params
        .iter()
        .map(|p| {
            (
                p.name.clone(),
                super::Var {
                    ty: p.ty.clone(),
                    pos: p.pos,
                    lock: false,
                    maybe_nothing: true,
                    counter: false,
                },
            )
        })
        .collect()
}
