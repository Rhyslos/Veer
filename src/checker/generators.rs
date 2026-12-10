//! Checking a game's own helpers that keep something between uses: its own random numbers
//! (`Random dice: 42;`, then `dice.int(1, 6)`) and springs (`Spring cam: 0.3;`, then
//! `at: cam.follow(at, target, delta);`).

use super::Checker;
use crate::ast::{shown, Expr, Type};
use crate::mistake::Pos;

/// The tools a game's own generator has, the same as `Random`'s but `seed`.
const RANDOM_TOOLS: &[&str] = &[
    "int",
    "float",
    "range",
    "chance",
    "pick",
    "weighted",
    "direction",
    "insideCircle",
    "insideSphere",
];

impl Checker<'_> {
    /// A tool on a game's own generator: `dice.int(1, 6)`, `dice.pick(loot)`.
    pub(super) fn own_random_tool(
        &mut self,
        of: &Expr,
        name: &str,
        args: &mut [Expr],
        pos: Pos,
    ) -> (Type, bool) {
        let s = shown(of);
        if RANDOM_TOOLS.contains(&name) {
            return self.library_tool("Random", name, args, pos, None);
        }
        for arg in args.iter_mut() {
            self.expr(arg, None);
        }
        let message = if name == "seed" {
            format!(
                "A generator of your own gets its seed when it's made, so it has no `.seed()`. \
                 To start it again from a seed, give it a new one: `{s}: 42;`."
            )
        } else {
            let listed: Vec<String> = RANDOM_TOOLS.iter().map(|t| format!("`{t}`")).collect();
            format!(
                "A `Random` has no tool called `.{name}()`. Its tools are {}, as in \
                 `{s}.int(1, 6)`.",
                super::values::in_words(&listed, "and")
            )
        };
        self.mistakes.add(pos, message);
        (Type::Unknown, false)
    }

    /// A tool on a spring: `cam.follow(at, target, delta)` or `cam.reset()`.
    pub(super) fn spring_tool(
        &mut self,
        of: &Expr,
        name: &str,
        args: &mut [Expr],
        pos: Pos,
        as_value: bool,
    ) -> (Type, bool) {
        let s = shown(of);
        let example = format!("`at: {s}.follow(at, target, delta);`");
        match name {
            "follow" => {}
            "reset" => {
                for arg in args.iter_mut() {
                    self.expr(arg, None);
                }
                if !args.is_empty() {
                    self.mistakes.add(
                        pos,
                        format!("`.reset()` takes no values: write `{s}.reset();`."),
                    );
                }
                if as_value {
                    self.mistakes.add(
                        pos,
                        format!(
                            "`{s}.reset()` gives nothing back, so it can't be used as a value. \
                             Write it on a line of its own: `{s}.reset();`."
                        ),
                    );
                }
                return (Type::Unknown, true);
            }
            _ => {
                for arg in args.iter_mut() {
                    self.expr(arg, None);
                }
                self.mistakes.add(
                    pos,
                    format!(
                        "A `Spring` has no `.{name}()`: its tools are `follow()`, which moves a \
                         value smoothly towards a target, as in {example}, and `reset()`, which \
                         stops it where it is."
                    ),
                );
                return (Type::Unknown, false);
            }
        }
        if args.len() != 3 {
            self.mistakes.add(
                pos,
                format!(
                    "`.follow()` takes where the value is now, where it's going, and the \
                     seconds since the last frame: {example}."
                ),
            );
            for arg in args.iter_mut() {
                self.expr(arg, None);
            }
            return (Type::Unknown, false);
        }
        self.expr(&mut args[0], None);
        self.not_a_range(&args[0]);
        let kind = args[0].ty.clone();
        let gives = match &kind {
            Type::Int | Type::Float => Type::Float,
            Type::Vector2 | Type::Vector3 | Type::Unknown => kind.clone(),
            other => {
                self.mistakes.add(
                    args[0].pos,
                    format!(
                        "A spring follows a number or a vector, and `{}` is {}. Give it one: \
                         {example}.",
                        shown(&args[0]),
                        other.plain()
                    ),
                );
                Type::Unknown
            }
        };
        let target_ty = if kind.is_vector() {
            kind.clone()
        } else {
            Type::Float
        };
        self.expr(&mut args[1], Some(target_ty.clone()));
        self.not_a_range(&args[1]);
        let number = |t: &Type| matches!(t, Type::Int | Type::Float);
        if !(gives == Type::Unknown || (target_ty == Type::Float && number(&args[1].ty))) {
            self.fit(&target_ty, &mut args[1], "Where a spring's value goes");
        }
        self.expr(&mut args[2], Some(Type::Float));
        self.not_a_range(&args[2]);
        if !number(&args[2].ty) {
            self.fit(&Type::Float, &mut args[2], "The seconds in `.follow()`");
        }
        (gives, false)
    }
}
