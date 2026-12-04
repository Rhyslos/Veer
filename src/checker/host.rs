//! A host's fields (RULEBOOK section 18): a host, such as a game engine, can give every module
//! it puts on its things fields of its own, filled by the host (`entity`, say). Every module
//! has them, as if written in its `has`, locked; a module whose own code uses one is one the
//! host puts on its things, so it can't be a single module.

use super::modules::FieldInfo;
use super::Checker;
use crate::mistake::Pos;

impl Checker<'_> {
    /// Whether `name` is a field the host gives modules.
    pub(super) fn is_host_field(&self, name: &str) -> bool {
        self.host_fields.iter().any(|(n, _)| n == name)
    }

    /// The host's field called `name`, for a module written at `pos`, if the host gives one.
    pub(super) fn host_field(&self, name: &str, pos: Pos) -> Option<FieldInfo> {
        let (name, ty) = self.host_fields.iter().find(|(n, _)| n == name)?;
        Some(FieldInfo {
            name: name.clone(),
            ty: ty.clone(),
            pos,
            lock: true,
            part: false,
            state: false,
            kept: false,
            owner: String::new(),
            private: false,
            is_static: false,
        })
    }

    /// Whether `field` is written `lock` in the host's library: the host keeps it, so game code
    /// can only read it (`entity.isOnGround`).
    pub(super) fn host_keeps(&self, field: &FieldInfo) -> bool {
        field.lock && Some(field.pos.file) == self.host_library
    }

    /// The mistake for setting a field the host keeps: `s` is how it's written.
    pub(super) fn host_kept_set(&self, s: &str, module: &str) -> String {
        format!(
            "`{s}` can only be read: the host keeps it, so game code reads it but never sets it. \
             To change it, look in the host's documents for a method of `{module}` that does."
        )
    }

    /// The module being checked uses the host's field `name` at `pos`, so it's one the host
    /// puts on its things: a template, even if the code never says `new` for it.
    pub(super) fn uses_host_field(&mut self, name: &str, pos: Pos) {
        let Some(module) = self.module.clone() else {
            return;
        };
        if self.modules.get(&module).is_some_and(|m| m.single) {
            self.mistakes.add(
                pos,
                format!(
                    "`{module}` is a single module, and `{name}` is filled in by the host only for \
                     the modules it puts on its things, which are templates, one for each thing. \
                     Take `single` out: `module {module} {{ … }}`."
                ),
            );
            return;
        }
        if let Some(info) = self.modules.get_mut(&module) {
            if info.made.as_ref().is_none_or(|(p, _)| *p > pos) {
                info.made = Some((
                    pos,
                    format!("it uses `{name}`, which the host fills in for the modules it puts on its things"),
                ));
            }
        }
    }

    /// The mistake for a module's own field or method named like one of the host's fields.
    pub(super) fn host_field_taken(&mut self, name: &str, pos: Pos, module: &str, what: &str) {
        let lower = module[..1].to_lowercase() + &module[1..];
        self.mistakes.add(
            pos,
            format!(
                "Every module already has `{name}`: the host fills it in for each module it puts \
                 on its things, so {what} can't be called that. Give it another name, like \
                 `{lower}{}`.",
                capital(name)
            ),
        );
    }

    /// The mistake for giving the host's field a value.
    pub(super) fn host_field_set(&mut self, name: &str, pos: Pos) {
        self.mistakes.add(
            pos,
            format!(
                "`{name}` is filled in by the host for each module it puts on its things, so it \
                 can't be given a value here. Its own fields can be changed, like any other \
                 module's."
            ),
        );
    }
}

/// A name with a capital first letter: `Entity` for `entity`.
fn capital(name: &str) -> String {
    let mut letters = name.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}
