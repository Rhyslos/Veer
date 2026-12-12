//! Writing data blocks as Luau: their shapes, their values, reading and changing one value,
//! and `attach`.
//!
//! A data block's shape is made once, at the start of the program (`D.Move = V.shape(…)`), so
//! it's ready wherever a value of it is made, even an attached one above its `data` line. A
//! data block's values are a table with the shape as its metatable:
//! `setmetatable({v_speed = 9, v_clip = "sprint"}, D.Move)`.
//!
//! **A data block is never changed once made.** `sprint.speed: 3;` makes a new one with that
//! value changed, and gives it to `sprint`: so handing one over (to a variable, a field, an
//! array, a method) is a copy without copying anything, and a copy can never change the
//! original. The same goes for vectors (`at.y: 0;`), and for both inside each other.
//!
//! `attach Move: Pose { … }` makes a table from each option's path to its values, kept in `A`
//! under `"Pose:Move"`; `pose.speed` is `A["Pose:Move"][pose.path].v_speed`.

use std::fmt::Write as _;

use super::{luau_text, Writer};
use crate::ast::{shown, AttachDef, DataDef, Expr, ExprKind, Type};

impl Writer {
    /// A data block's shape: `D.Move = V.shape("Move", {"speed", "clip"}, {"speed"});`, the
    /// last list naming the values that are `float`s, so they show with their point.
    pub(super) fn shape(&self, d: &DataDef) -> String {
        let names: Vec<String> = d.values.iter().map(|v| luau_text(&v.name)).collect();
        let floats: Vec<String> = d
            .values
            .iter()
            .filter(|v| v.ty == Type::Float)
            .map(|v| luau_text(&v.name))
            .collect();
        // For `Save` and a host reading and writing fields: what each value is, worked out
        // the first time it's needed, once every state is made.
        let kinds: Vec<String> = d.values.iter().map(|v| self.save_kind(&v.ty)).collect();
        let kinds = format!(", function() return {{{}}} end", kinds.join(", "));
        // A data block known inside by another name shows the name it was written with.
        let shown = match self.renamed.iter().find(|(inside, _)| *inside == d.name) {
            Some((_, written)) => format!(" D.{}.shown = {};", d.name, luau_text(written)),
            None => String::new(),
        };
        format!(
            "D.{} = V.shape({}, {{{}}}, {{{}}}{kinds});{shown}",
            d.name,
            luau_text(&d.name),
            names.join(", "),
            floats.join(", ")
        )
    }

    /// `attach Move: Pose { … }`: made between the pieces of top-level code, like a state, each
    /// option's values on its own line.
    pub(super) fn attach(&mut self, a: &AttachDef) {
        let t = self.hidden("t");
        self.put(a.pos.line, &format!("end; do local {t} = {{}};"));
        self.depth += 1;
        for entry in a.entries.iter().filter(|e| !e.covers.is_empty()) {
            self.line = entry.pos.line;
            let value = self.value(&entry.value);
            let d = self.hidden("d");
            let mut text = format!("local {d} = {value};");
            for path in &entry.covers {
                let _ = write!(text, " {t}[{}] = {d};", luau_text(path));
            }
            self.put(entry.pos.line, &text);
        }
        self.depth -= 1;
        let key = luau_text(&format!("{}:{}", a.state, a.data));
        self.put(
            a.close.line,
            &format!("A[{key}] = {t}; end; P[#P + 1] = function()"),
        );
    }

    /// Values to do with data blocks; `None` for every other value.
    pub(super) fn data_kinds(&mut self, e: &Expr) -> Option<String> {
        Some(match &e.kind {
            ExprKind::DataValue(fields) => {
                let Type::Data(data) = &e.ty else {
                    unreachable!("the checker gives every data block its shape")
                };
                let values: Vec<String> = fields
                    .iter()
                    .map(|(name, _, value)| {
                        let v = self.value(value);
                        // An array or grid going in is a copy of its own.
                        let fresh = matches!(value.kind, ExprKind::List(_) | ExprKind::Nothing);
                        if matches!(value.ty, Type::Array(_) | Type::Grid(_)) && !fresh {
                            format!("v_{name} = V.copy_held({v})")
                        } else {
                            format!("v_{name} = {v}")
                        }
                    })
                    .collect();
                format!("setmetatable({{{}}}, D.{data})", values.join(", "))
            }
            ExprKind::DataField { of, name } => {
                let copy = !std::mem::take(&mut self.no_copy)
                    && matches!(e.ty, Type::Array(_) | Type::Grid(_));
                let message = format!("{} is nothing, so its {name} can't be read.", shown(of));
                let v = self.checked(of, &message);
                // An array or grid taken out of a data block is a copy, unless it's only read.
                if copy {
                    format!("V.copy_held({v}.v_{name})")
                } else {
                    format!("{v}.v_{name}")
                }
            }
            ExprKind::Attached {
                of,
                state,
                data,
                name,
            } => {
                let message = format!(
                    "{} is nothing, so it has no {name}: only an option has attached values.",
                    shown(of)
                );
                let copy = !std::mem::take(&mut self.no_copy)
                    && matches!(e.ty, Type::Array(_) | Type::Grid(_));
                let o = self.checked(of, &message);
                let key = luau_text(&format!("{state}:{data}"));
                if copy {
                    format!("V.copy_held(A[{key}][{o}.path].v_{name})")
                } else {
                    format!("A[{key}][{o}.path].v_{name}")
                }
            }
            _ => return None,
        })
    }

    /// `at.y: 0;`, `sprint.speed: 3;`, `bag["apple"].amount -: 1;` or
    /// `hero.move.at.y +: 1;`: a value inside data blocks (and a vector) is changed by giving
    /// each holder, from the inside out, a new one with that value changed, down to the
    /// variable, field or array item that holds the outermost. Each holder is read once, and
    /// checked not to be nothing. An array or grid kept in a data block (`bag.rows[0][1]: 5;`)
    /// is changed the same way: a copy with the item changed (`V.changed`).
    pub(super) fn set_path(&mut self, target: &Expr, value: &Expr) -> String {
        self.set_path_with(target, &mut |w: &mut Writer, _| w.value(value))
    }

    /// The same, with the new innermost value written by `new_value`, given how to read the
    /// value it replaces. While it's written, `self.held` reads the holder of a data block's
    /// value or a vector's part (for `+:`), or the item itself for an array's item.
    pub(super) fn set_path_with(
        &mut self,
        target: &Expr,
        new_value: &mut dyn FnMut(&mut Writer, &str) -> String,
    ) -> String {
        // The steps from the outermost holder in: what each changes, and the holder it's read
        // from.
        let mut steps: Vec<(Step, &Expr)> = Vec::new();
        let mut at = target;
        loop {
            match &at.kind {
                ExprKind::Part { of, name } => {
                    steps.push((Step::Part(name.clone()), of));
                    at = of;
                }
                ExprKind::DataField { of, name } => {
                    steps.push((Step::Value(name.clone()), of));
                    at = of;
                }
                ExprKind::Index { of, keys } if crate::ast::owned_by_data(of) => {
                    steps.push((Step::Item(keys), of));
                    at = of;
                }
                _ => break,
            }
        }
        steps.reverse();
        let mut text = String::from("do ");
        let (read, write) = self.place(at, &mut text);
        let mut holders: Vec<String> = Vec::new();
        let mut keys: Vec<Vec<String>> = Vec::new();
        for (i, (step, holder)) in steps.iter().enumerate() {
            let h = shown(holder);
            let message = match step {
                Step::Part(name) => format!(
                    "{h} is nothing, so its {name} can't be changed. Give it a vector first, like \
                     `{h}: [0, 0, 0];`."
                ),
                Step::Value(name) => format!(
                    "{h} is nothing, so its {name} can't be changed. Give it a value first, or \
                     ask before changing it: `is {h} != nothing? then {{ … }}`."
                ),
                Step::Item(_) => format!(
                    "{h} is nothing, so its items can't be given a value. Give it a value \
                     first, or ask before changing it: `is {h} != nothing? then {{ … }}`."
                ),
            };
            let from = match holders.last() {
                None => read.clone(),
                Some(outer) => self.step_read(&steps[i - 1], outer, &keys[i - 1]),
            };
            let held = self.hidden("h");
            let _ = write!(
                text,
                "local {held} = {}; ",
                super::values::or_miss(&from, &luau_text(&message))
            );
            let ks = match step {
                Step::Item(k) => {
                    let ks = self.keys(holder, k);
                    let names: Vec<String> = ks.iter().map(|_| self.hidden("k")).collect();
                    let _ = write!(text, "local {} = {}; ", names.join(", "), ks.join(", "));
                    names
                }
                _ => Vec::new(),
            };
            holders.push(held);
            keys.push(ks);
        }
        let old = match (steps.last(), holders.last()) {
            (Some(step), Some(held)) => self.step_read(step, held, keys.last().unwrap()),
            _ => read.clone(),
        };
        self.held = match steps.last() {
            Some((Step::Item(_), _)) => Some(old.clone()),
            _ => holders.last().cloned(),
        };
        let mut new = new_value(self, &old);
        self.held = None;
        // An array or grid going into a data block is a copy of its own.
        if steps
            .last()
            .is_some_and(|(s, _)| matches!(s, Step::Value(_)))
            && matches!(target.ty, Type::Array(_) | Type::Grid(_))
        {
            new = format!("V.copy_held({new})");
        }
        for (((step, holder), held), ks) in steps.iter().zip(&holders).zip(&keys).rev() {
            new = match step {
                Step::Part(name) => match super::maths::sized_helper(&holder.ty, name) {
                    Some(helper) => format!("{helper}({held}, {new})"),
                    None => format!("V.with({held}, \"{name}\", {new})"),
                },
                Step::Value(name) => format!("V.dwith({held}, \"v_{name}\", {new})"),
                Step::Item(_) if matches!(holder.ty, Type::Grid(_)) => format!(
                    "V.changed({held}, V.grid_set, {}, {new}, {})",
                    ks.join(", "),
                    luau_text(&shown(holder))
                ),
                Step::Item(_) => format!("V.changed({held}, V.set, {}, {new})", ks[0]),
            };
        }
        let _ = write!(text, "{} end;", write(new));
        text
    }

    /// The variable, field or array item holding the outermost value in a change: any locals
    /// it needs go into `text`, and it gives how to read it and how to give it a new value.
    fn place(&mut self, base: &Expr, text: &mut String) -> (String, Box<dyn Fn(String) -> String>) {
        match &base.kind {
            ExprKind::Name(var) => {
                let place = self.name(var);
                let read = place.clone();
                (read, Box::new(move |new| format!("{place} = {new};")))
            }
            ExprKind::FieldOf { of, name } => {
                let o = self.module_value(of, &format!("its {name} can't be read"));
                let m = self.hidden("o");
                let _ = write!(text, "local {m} = {o}; ");
                let field = format!("{m}.v_{name}");
                let read = field.clone();
                (read, Box::new(move |new| format!("{field} = {new};")))
            }
            ExprKind::Index { of, keys } => {
                let a = self.checked(
                    of,
                    &format!("{} is nothing, so its items can't be changed.", shown(of)),
                );
                let ks = self.keys(of, keys);
                let arr = self.hidden("a");
                let names: Vec<String> = (0..ks.len()).map(|_| self.hidden("k")).collect();
                let _ = write!(
                    text,
                    "local {arr}, {} = {a}, {}; ",
                    names.join(", "),
                    ks.join(", ")
                );
                match of.ty {
                    Type::Grid(_) => {
                        let at = names.join(", ");
                        let read = self.item_read(of, keys, &arr, &names);
                        let shown_as = luau_text(&shown(of));
                        (
                            read,
                            Box::new(move |new| {
                                format!("V.grid_set({arr}, {at}, {new}, {shown_as});")
                            }),
                        )
                    }
                    _ => {
                        let key = names[0].clone();
                        let read = self.item_read(of, keys, &arr, &names);
                        (
                            read,
                            Box::new(move |new| format!("V.set({arr}, {key}, {new});")),
                        )
                    }
                }
            }
            _ => unreachable!("the checker lets only places through"),
        }
    }
}

/// One step into a value being changed: a vector's part, a data block's value, or an item of
/// an array or grid kept in a data block.
enum Step<'e> {
    Part(String),
    Value(String),
    Item(&'e [Expr]),
}

impl Writer {
    /// How a step reads what it changes from `held` (the value `holder` holds), with its keys
    /// already in locals.
    fn step_read(&self, (step, holder): &(Step, &Expr), held: &str, keys: &[String]) -> String {
        match step {
            Step::Part(name) => format!("{held}.{name}"),
            Step::Value(name) => format!("{held}.v_{name}"),
            Step::Item(written) => self.item_read(holder, written, held, keys),
        }
    }
}
