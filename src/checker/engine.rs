//! Checking what meets the engine (RULEBOOK section 18): a module's `entity` and its parts,
//! and `Input`, read by the game's own actions.

use super::Checker;
use crate::ast::{shown, Arg, Expr, ExprKind, Type};
use crate::mistake::Pos;

/// An entity's parts, each with its type, in the order the rulebook gives them.
const PARTS: &[(&str, Type)] = &[
    ("position", Type::Vector2),
    ("turn", Type::Float),
    ("size", Type::Float),
    ("mirrored", Type::Bool),
];

/// The state holding the game's actions, from `import Action from "game";`.
pub(super) const ACTIONS: &str = "Action";

/// The parts in words, for mistakes.
const PARTS_IN_WORDS: &str = "`position` (a `Vector2`), `turn` (in degrees), `size` (1 as made) \
                              and `mirrored` (`true` or `false`)";

/// How each part is given a value, for mistakes.
fn part_example(name: &str) -> &'static str {
    match name {
        "position" => "`entity.position: [0, 2];`",
        "turn" => "`entity.turn: 90;`",
        "size" => "`entity.size: 2;`",
        _ => "`entity.mirrored: true;`",
    }
}

/// The type of an entity's part, if it has one by that name.
pub(super) fn part_type(name: &str) -> Option<Type> {
    PARTS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, t)| t.clone())
}

impl Checker<'_> {
    /// `entity.position`: one of an entity's parts. `None` when `of` isn't an entity, so
    /// something else can look at it.
    pub(super) fn entity_part(
        &mut self,
        e: &mut Expr,
        name: &str,
        name_pos: Pos,
    ) -> Option<(Type, bool)> {
        let ExprKind::Field { of, .. } = &mut e.kind else {
            return None;
        };
        if of.ty != Type::Entity {
            return None;
        }
        let Some(ty) = part_type(name) else {
            let s = shown(of);
            let close = PARTS
                .iter()
                .map(|(n, _)| *n)
                .find(|n| n.eq_ignore_ascii_case(name));
            let other = match name {
                "rotation" | "angle" => Some("turn"),
                "scale" => Some("size"),
                "flipped" | "flip" | "flipX" => Some("mirrored"),
                "pos" | "at" | "place" => Some("position"),
                _ => None,
            };
            let message = match (close, other) {
                (Some(close), _) => format!(
                    "An entity has no part called `{name}`. Capitals matter in names: did you \
                     mean `{s}.{close}`?"
                ),
                (None, Some(other)) => format!(
                    "An entity has no part called `{name}`: Veer calls it `{other}`, so write \
                     `{s}.{other}`."
                ),
                (None, None) => format!(
                    "An entity has no part called `{name}`. Its parts are {PARTS_IN_WORDS}: \
                     `{s}.position`."
                ),
            };
            self.mistakes.add(name_pos, message);
            return Some((Type::Unknown, false));
        };
        let of = std::mem::replace(of, Box::new(Expr::new(ExprKind::Me, e.pos)));
        e.kind = ExprKind::FieldOf {
            of,
            name: name.to_string(),
        };
        Some((ty, false))
    }

    /// `entity.position()`: an entity's parts are read without brackets, and it has no tools.
    pub(super) fn entity_tool(&mut self, e: &mut Expr) -> Option<(Type, bool)> {
        let ExprKind::Tool { of, name, args } = &mut e.kind else {
            return None;
        };
        if of.ty != Type::Entity {
            return None;
        }
        for arg in args.iter_mut() {
            self.expr(&mut arg.value, None);
        }
        let s = shown(of);
        let message = if part_type(name).is_some() {
            format!(
                "`{s}.{name}` is one of the entity's parts, read without brackets: `{s}.{name}`."
            )
        } else {
            format!(
                "An entity has no tools in this version of Veer: it has its parts, \
                 {PARTS_IN_WORDS}, read and changed with `:`, like {}.",
                part_example("position")
            )
        };
        self.mistakes.add(e.pos, message);
        Some((Type::Unknown, false))
    }

    /// `entity: …;`: the engine fills `entity`, so code never gives it a value.
    pub(super) fn entity_set(&mut self, pos: Pos) {
        self.mistakes.add(
            pos,
            "`entity` is filled by the engine with the entity this module is put on, so it can't \
             be given a value. Change its parts instead, like `entity.position: [0, 2];`.",
        );
    }

    /// `entity.size: 2;` and the like: the part's type, and a mistake for the wrong kind of
    /// value. `name` is the part.
    pub(super) fn entity_part_set(
        &mut self,
        pos: Pos,
        target: &Expr,
        name: &str,
        value: &mut Expr,
        short: Option<&'static str>,
    ) {
        let ty = part_type(name).unwrap_or(Type::Unknown);
        let s = shown(target);
        if let Some(sign) = short {
            if ty == Type::Bool {
                self.expr(value, None);
                self.mistakes.add(
                    pos,
                    format!(
                        "`{s}` is `true` or `false`, so nothing can be added to it or taken from \
                         it. Give it a value: {}.",
                        part_example(name)
                    ),
                );
                return;
            }
            let held = Expr {
                kind: target.kind.clone(),
                pos,
                ty: ty.clone(),
                maybe_nothing: false,
            };
            let right = std::mem::replace(value, Expr::new(ExprKind::Nothing, pos));
            *value = Expr::new(
                ExprKind::Binary {
                    sign: if sign == "+:" { "+" } else { "-" },
                    left: Box::new(held),
                    right: Box::new(right),
                },
                pos,
            );
        }
        self.expr(value, Some(ty.clone()));
        self.not_a_range(value);
        if value.ty == Type::Nothing {
            self.mistakes.add(
                value.pos,
                format!(
                    "An entity's parts always have a value, so `{s}` can't be `nothing`. Give it \
                     one: {}.",
                    part_example(name)
                ),
            );
            return;
        }
        if ty == Type::Float && value.ty == Type::Int {
            return;
        }
        self.fit(&ty, value, &format!("`{s}`"));
    }

    /// `Input.isPressed(Action.Jump)`, `Input.isHeld(…)`, `Input.isReleased(…)` and
    /// `Input.axis(Action.Move)`.
    pub(super) fn input_call(&mut self, name: &str, args: &mut [Arg], pos: Pos) -> (Type, bool) {
        let gives = match name {
            "isPressed" | "isHeld" | "isReleased" => Type::Bool,
            "axis" => Type::Vector2,
            _ => {
                for arg in args.iter_mut() {
                    self.expr(&mut arg.value, None);
                }
                let close = ["isPressed", "isHeld", "isReleased", "axis"]
                    .into_iter()
                    .find(|n| n.eq_ignore_ascii_case(name));
                let message = match (close, name) {
                    (Some(close), _) => format!(
                        "`Input` has no tool called `{name}`. Capitals matter in names: did you \
                         mean `Input.{close}`?"
                    ),
                    (None, "pressed" | "isDown" | "down" | "justPressed" | "wasPressed") => {
                        "`Input` has no tool called `".to_string()
                            + name
                            + "`. For the one tick an action starts, write \
                               `Input.isPressed(Action.Jump)`; for every tick it's down, \
                               `Input.isHeld(Action.Jump)`."
                    }
                    (None, "held" | "pressing") => format!(
                        "`Input` has no tool called `{name}`: write `Input.isHeld(Action.Jump)`."
                    ),
                    (None, "released" | "justReleased" | "wasReleased" | "isUp" | "up") => format!(
                        "`Input` has no tool called `{name}`: for the one tick an action is let \
                         go, write `Input.isReleased(Action.Jump)`."
                    ),
                    _ => format!(
                        "`Input` has no tool called `{name}`. It holds `isPressed`, `isHeld`, \
                         `isReleased` and `axis`, each given one of the game's actions: \
                         `Input.isHeld(Action.Jump)`."
                    ),
                };
                self.mistakes.add(pos, message);
                return (Type::Unknown, false);
            }
        };
        let example = if name == "axis" {
            "`Input.axis(Action.Move)`".to_string()
        } else {
            format!("`Input.{name}(Action.Jump)`")
        };
        if let Some((arg_name, at)) = args.iter().find_map(|a| a.name.clone()) {
            self.mistakes.add(
                at,
                format!("`Input.{name}()` doesn't take named values: leave out `{arg_name}:`."),
            );
        }
        if args.len() != 1 {
            for arg in args.iter_mut() {
                self.expr(&mut arg.value, None);
            }
            self.mistakes.add(
                pos,
                format!("`Input.{name}()` takes one of the game's actions: {example}."),
            );
            return (gives, false);
        }
        let action = &mut args[0].value;
        self.expr(action, None);
        self.not_a_range(action);
        match &action.ty {
            Type::State(state) if &**state == ACTIONS => {}
            Type::Unknown | Type::Nothing => {}
            Type::Text => {
                let written = match &action.kind {
                    ExprKind::Text(t) if is_name(t) => t.clone(),
                    _ => "Jump".to_string(),
                };
                self.mistakes.add(
                    action.pos,
                    format!(
                        "Actions are named by the game's `Action`, not by text, so a misspelt \
                         one is found before the game runs: write `Input.{name}(Action.{written})`, \
                         with `import Action from \"game\";` at the top of the file."
                    ),
                );
            }
            other => {
                self.mistakes.add(
                    action.pos,
                    format!(
                        "`Input.{name}()` takes one of the game's actions, and `{}` is {}. Write \
                         {example}, with `import Action from \"game\";` at the top of the file: \
                         `Action` holds the actions made in the editor.",
                        shown(action),
                        other.plain()
                    ),
                );
            }
        }
        (gives, false)
    }
}

/// Whether text could be an action's name: `Jump`, not `jump now`.
fn is_name(text: &str) -> bool {
    let mut letters = text.chars();
    letters.next().is_some_and(|c| c.is_ascii_alphabetic())
        && letters.all(|c| c.is_ascii_alphanumeric() || c == '_')
}
