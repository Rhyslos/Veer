//! A field given a new starting value in a module built on another, written short: `cost: 7;`
//! in `module LichKing like Card`, where Card has `int cost: 1;` (decision 176). It's the same
//! field as Card's, so it takes everything but its starting value from there: its type, its
//! marks (`private`, `lock`) and, unless it writes its own, its hints for a Properties panel.

use std::collections::HashMap;

use super::Checker;
use crate::ast::{Expr, ExprKind, Hints, KeptHints, Statement};
use crate::mistake::Pos;

/// What a field's hints are, by module and field: its hints, its group, and the module its
/// range is written in.
type HintsKept = HashMap<(String, String), (Hints, Option<(String, Pos)>, Option<String>)>;

impl Checker<'_> {
    /// Gives each short field the type and marks of the field it gives a new starting value,
    /// after every module's own fields are known. A module's parent is done before it, so a
    /// short field further down a chain finds its parent's already filled in.
    pub(super) fn resolve_short_fields(&mut self, statements: &mut [Statement]) {
        let mut kept: HintsKept = HashMap::new();
        for s in statements.iter() {
            let Statement::Module(d) = s else { continue };
            for f in d.has.iter().flat_map(|h| &h.fields) {
                kept.insert(
                    (d.name.clone(), f.name.clone()),
                    (
                        f.hints.clone(),
                        f.group.clone(),
                        f.hints.range.as_ref().map(|_| d.name.clone()),
                    ),
                );
            }
        }
        let mut order: Vec<(usize, usize)> = statements
            .iter()
            .enumerate()
            .filter_map(|(i, s)| match s {
                Statement::Module(d)
                    if self.is_module(&d.name)
                        && d.has.iter().flat_map(|h| &h.fields).any(|f| f.short) =>
                {
                    Some((self.chain(&d.name).len(), i))
                }
                _ => None,
            })
            .collect();
        order.sort_unstable();
        for (_, i) in order {
            let Statement::Module(d) = &mut statements[i] else {
                continue;
            };
            let parent = self.modules.get(&d.name).and_then(|m| m.like.clone());
            let Some(has) = &mut d.has else { continue };
            for f in has.fields.iter_mut().filter(|f| f.short) {
                let Some(parent) = &parent else {
                    let ty = literal_type(f.value.as_ref()).unwrap_or("int");
                    let value = f
                        .value
                        .as_ref()
                        .map(crate::ast::shown)
                        .unwrap_or_else(|| "…".to_string());
                    self.mistakes.add(
                        f.name_pos,
                        format!(
                            "`{0}` needs its type: a field is written with its type, its name and \
                             a value, as in `{ty} {0}: {value};`. Only a module built on another \
                             with `like` gives one of that module's fields a new starting value \
                             without its type. If this line is meant to set something when {1}, \
                             it goes in `init`: `init {{ {0}: {value}; }}`.",
                            f.name,
                            when_made(&d.name, d.one_of_a_kind)
                        ),
                    );
                    continue;
                };
                match self.field_of(parent, &f.name) {
                    Some(theirs) if !theirs.state && !theirs.kept => {
                        f.ty = theirs.ty.clone();
                        f.private |= theirs.private;
                        f.lock |= theirs.lock;
                        let mut range_from = None;
                        if let Some((hints, group, from)) =
                            kept.get(&(theirs.owner.clone(), f.name.clone())).cloned()
                        {
                            // Each hint is kept unless this field writes its own.
                            let mut tip = false;
                            if f.hints.range.is_none() && hints.range.is_some() {
                                f.hints.range = hints.range;
                                range_from = from;
                            }
                            if f.hints.tip.is_none() && hints.tip.is_some() {
                                f.hints.tip = hints.tip;
                                tip = true;
                            }
                            if range_from.is_some() || tip {
                                f.kept_hints = Some(KeptHints {
                                    range_from: range_from.clone(),
                                    tip,
                                });
                            }
                            if f.group.is_none() {
                                f.group = group;
                            }
                        }
                        let from = if f.hints.range.is_some() {
                            Some(range_from.unwrap_or_else(|| d.name.clone()))
                        } else {
                            None
                        };
                        kept.insert(
                            (d.name.clone(), f.name.clone()),
                            (f.hints.clone(), f.group.clone(), from),
                        );
                        if let Some(info) = self.modules.get_mut(&d.name) {
                            if let Some(mine) = info.fields.iter_mut().find(|g| g.name == f.name) {
                                mine.ty = f.ty.clone();
                                mine.private = f.private;
                                mine.lock = f.lock;
                            }
                        }
                    }
                    // A method of that name: pointed out with the other clashes with `like`.
                    _ if self.method_of(parent, &f.name).is_some() => {}
                    _ => {
                        let message = format!(
                            "{} If this line is meant to set something when {}, it goes in \
                             `init`: `init {{ {}: {}; }}`.",
                            self.not_a_parent_field(parent, &f.name, f.value.as_ref()),
                            when_made(&d.name, d.one_of_a_kind),
                            f.name,
                            f.value
                                .as_ref()
                                .map(crate::ast::shown)
                                .unwrap_or_else(|| "…".to_string())
                        );
                        self.mistakes.add(f.name_pos, message);
                    }
                }
            }
        }
    }

    /// The mistake for `cots: 7;` in a module built on `parent`, which has no field `cots`.
    fn not_a_parent_field(&self, parent: &str, name: &str, value: Option<&Expr>) -> String {
        let fields: Vec<String> = self
            .all_fields(parent)
            .into_iter()
            .filter(|f| !f.state && !f.kept)
            .map(|f| f.name)
            .collect();
        let ty = literal_type(value).unwrap_or("int");
        let value = value
            .map(crate::ast::shown)
            .unwrap_or_else(|| "…".to_string());
        let add = format!("To add a new field, give its type: `{ty} {name}: {value};`.");
        if let Some(close) = closest(name, &fields) {
            return format!(
                "`{name}` isn't one of {parent}'s fields, so it can't be given a new starting \
                 value here. Did you mean `{close}`? {add}"
            );
        }
        let list = match fields.as_slice() {
            [] => format!("{parent} has no fields"),
            [one] => format!("its field is `{one}`"),
            [rest @ .., last] => format!(
                "it has {} and `{last}`",
                rest.iter()
                    .map(|f| format!("`{f}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        };
        format!(
            "`{name}` isn't one of {parent}'s fields ({list}), so it can't be given a new \
             starting value here. {add}"
        )
    }
}

/// "a goblin is made", or "Game is made" for a single module: when a module's `init` runs, for
/// mistakes that say what goes there.
pub(super) fn when_made(module: &str, single: bool) -> String {
    if single {
        return format!("{module} is made");
    }
    let lower = super::modules::lower_first(module);
    format!("{} {lower} is made", crate::ast::a_or_an(&lower))
}

/// The type a starting value written out plainly has, for examples in mistakes.
fn literal_type(value: Option<&Expr>) -> Option<&'static str> {
    match &value?.kind {
        ExprKind::Int(_) => Some("int"),
        ExprKind::Float(_) => Some("float"),
        ExprKind::Text(_) | ExprKind::Template(_) => Some("string"),
        ExprKind::Bool(_) => Some("bool"),
        ExprKind::Unary { value, .. } => literal_type(Some(value)),
        _ => None,
    }
}

/// The name in `known` that `name` is most likely a misspelling of: the same but for
/// capitals, or one or two letters different (one, for short names).
pub(super) fn closest<'a>(name: &str, known: &'a [String]) -> Option<&'a str> {
    if let Some(k) = known.iter().find(|k| k.eq_ignore_ascii_case(name)) {
        return Some(k);
    }
    let most = if name.chars().count() <= 4 { 1 } else { 2 };
    known
        .iter()
        .map(|k| (letters_apart(name, k), k))
        .filter(|(d, _)| *d <= most)
        .min_by_key(|(d, _)| *d)
        .map(|(_, k)| k.as_str())
}

/// How many letters must change to turn `a` into `b`: one put in, taken out, swapped for
/// another, or two side by side changing places.
fn letters_apart(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.to_lowercase().chars().collect();
    let b: Vec<char> = b.to_lowercase().chars().collect();
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = best;
        }
    }
    d[a.len()][b.len()]
}

#[cfg(test)]
mod tests {
    use super::{closest, letters_apart};

    #[test]
    fn letters_apart_counts_changes() {
        assert_eq!(letters_apart("cost", "cost"), 0);
        assert_eq!(letters_apart("cots", "cost"), 1);
        assert_eq!(letters_apart("helth", "health"), 1);
        assert_eq!(letters_apart("", "hp"), 2);
    }

    #[test]
    fn closest_finds_a_misspelling_only() {
        let known = vec![
            "cost".to_string(),
            "attack".to_string(),
            "health".to_string(),
        ];
        assert_eq!(closest("cots", &known), Some("cost"));
        assert_eq!(closest("Health", &known), Some("health"));
        assert_eq!(closest("atack", &known), Some("attack"));
        assert_eq!(closest("speed", &known), None);
        assert_eq!(closest("x", &[]), None);
    }
}
