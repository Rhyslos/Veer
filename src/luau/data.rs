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
        // For `Save`: what each value is, worked out the first time it's needed, once every
        // state is made.
        let kinds = if self.saves {
            let kinds: Vec<String> = d.values.iter().map(|v| self.save_kind(&v.ty)).collect();
            format!(", function() return {{{}}} end", kinds.join(", "))
        } else {
            String::new()
        };
        format!(
            "D.{} = V.shape({}, {{{}}}, {{{}}}{kinds});",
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
        for entry in &a.entries {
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
                    .map(|(name, _, value)| format!("v_{name} = {}", self.value(value)))
                    .collect();
                format!("setmetatable({{{}}}, D.{data})", values.join(", "))
            }
            ExprKind::DataField { of, name } => {
                let message = format!("{} is nothing, so its {name} can't be read.", shown(of));
                let v = self.checked(of, &message);
                format!("{v}.v_{name}")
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
                let o = self.checked(of, &message);
                let key = luau_text(&format!("{state}:{data}"));
                format!("A[{key}][{o}.path].v_{name}")
            }
            _ => return None,
        })
    }

    /// `at.y: 0;`, `sprint.speed: 3;`, `bag["apple"].amount -: 1;` or
    /// `hero.move.at.y +: 1;`: a value inside data blocks (and a vector) is changed by giving
    /// each holder, from the inside out, a new one with that value changed, down to the
    /// variable, field or array item that holds the outermost. Each holder is read once, and
    /// checked not to be nothing.
    pub(super) fn set_path(&mut self, target: &Expr, value: &Expr) -> String {
        // The steps from the outermost holder in: each value's name, whether it's a vector's
        // part, and the holder it's read from.
        let mut steps: Vec<(&str, bool, &Expr)> = Vec::new();
        let mut at = target;
        loop {
            match &at.kind {
                ExprKind::Part { of, name } => {
                    steps.push((name, true, of));
                    at = of;
                }
                ExprKind::DataField { of, name } => {
                    steps.push((name, false, of));
                    at = of;
                }
                _ => break,
            }
        }
        steps.reverse();
        let mut text = String::from("do ");
        let (read, write) = self.place(at, &mut text);
        let mut holders: Vec<String> = Vec::new();
        for (i, (name, part, holder)) in steps.iter().enumerate() {
            let h = shown(holder);
            let message = if *part {
                format!(
                    "{h} is nothing, so its .{name} can't be set. Give it a vector first, like \
                     `{h}: [0, 0, 0];`."
                )
            } else {
                format!(
                    "{h} is nothing, so its {name} can't be changed. Give it a value first, or \
                     ask before changing it: `is {h} != nothing? then {{ … }}`."
                )
            };
            let from = match holders.last() {
                None => read.clone(),
                Some(outer) => format!("{outer}.v_{}", steps[i - 1].0),
            };
            let held = self.hidden("h");
            let _ = write!(
                text,
                "local {held} = V.n({from}, {}); ",
                luau_text(&message)
            );
            holders.push(held);
        }
        self.held = holders.last().cloned();
        let mut new = self.value(value);
        self.held = None;
        for ((name, part, _), held) in steps.iter().zip(&holders).rev() {
            new = if *part {
                format!("V.with({held}, \"{name}\", {new})")
            } else {
                format!("V.dwith({held}, \"v_{name}\", {new})")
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
                let o = self.module_value(of, &format!(".{name} can't be read from it"));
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
                        let read = format!("V.grid_get({arr}, {at})");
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
                        let read = format!("V.get({arr}, {key})");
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
