//! Writing game maths as Luau: vectors, their parts and tools, rotations, colours, and the
//! tool boxes `Maths`, `Random`, `Rotation`, `Grid` and `Vector3`. The helpers are in
//! `maths.luau`.

use super::{luau_text, Writer};
use crate::ast::{shown, Arg, Expr, Type};

impl Writer {
    /// The values given to a tool, each checked not to be `nothing`.
    fn tool_args(&mut self, tool: &str, args: &[Arg]) -> Vec<String> {
        args.iter()
            .map(|a| {
                let message = format!("{} is nothing, so {tool} can't use it.", shown(&a.value));
                self.checked(&a.value, &message)
            })
            .collect()
    }

    /// A tool used on a vector or a rotation: `at.length()`, `facing.forward()`.
    pub(super) fn vector_tool(&mut self, of: &Expr, name: &str, args: &[Arg]) -> String {
        let message = format!("{} is nothing, so {name}() can't be used on it.", shown(of));
        let v = self.checked(of, &message);
        let values = self.tool_args(&format!("{name}()"), args);
        let helper = match name {
            "length" => "V.length",
            "normalized" => "V.normalized",
            "distanceTo" => "V.distance",
            "dot" => "V.dot",
            "cross" => "V.cross",
            "lerp" => "V.vlerp",
            "moveTowards" => "V.vmove",
            "angleTo" => "V.angle",
            "forward" => "V.forward",
            _ => unreachable!("the checker lets only known tools through"),
        };
        let mut all = vec![v];
        all.extend(values);
        format!("{helper}({})", all.join(", "))
    }

    /// A tool from a tool box: `Maths.sqrt(16)`, `Random.int(1, 6)`.
    pub(super) fn library_tool(&mut self, e: &Expr, lib: &str, name: &str, args: &[Arg]) -> String {
        let call = format!("{lib}.{name}()");
        let v = self.tool_args(&call, args);
        let s = args.first().map(|a| shown(&a.value)).unwrap_or_default();
        match (lib, name) {
            ("Maths", "sqrt") => {
                let message = format!(
                    "{s} is below 0, and Maths.sqrt() has no answer for a number below 0. Ask \
                     first: `is {s} >= 0? then {{ … }}`, or use `Maths.sqrt(Maths.abs({s}))`."
                );
                format!("V.sqrt({}, {})", v[0], luau_text(&message))
            }
            ("Maths", "pow") if e.ty == Type::Int => format!("V.ipow({}, {})", v[0], v[1]),
            ("Maths", "pow") => format!("V.fpow({}, {})", v[0], v[1]),
            ("Maths", "abs") => format!("math.abs({})", v[0]),
            ("Maths", "sign") => format!("math.sign({})", v[0]),
            ("Maths", "min") => format!("math.min({}, {})", v[0], v[1]),
            ("Maths", "max") => format!("math.max({}, {})", v[0], v[1]),
            ("Maths", "clamp") => format!("V.clamp({})", v.join(", ")),
            ("Maths", "lerp") => format!("V.lerp({})", v.join(", ")),
            ("Maths", "moveTowards") => format!("V.move_towards({})", v.join(", ")),
            ("Maths", "wrap") => format!("V.wrap({}, {})", v[0], v[1]),
            ("Maths", "sin") => format!("V.sin({})", v[0]),
            ("Maths", "cos") => format!("V.cos({})", v[0]),
            ("Maths", "atan2") => format!("V.atan2({}, {})", v[0], v[1]),
            ("Random", "int") => format!("V.random_int({}, {})", v[0], v[1]),
            ("Random", "float") => "math.random()".to_string(),
            ("Random", "chance") => format!("V.chance({})", v[0]),
            ("Random", "pick") => format!("V.pick({})", v[0]),
            ("Random", "direction") => "V.direction()".to_string(),
            ("Random", "seed") => format!("V.seed({})", v[0]),
            ("Rotation", "lookAt") => format!("V.look_at({}, {})", v[0], v[1]),
            ("Input", "isPressed") => format!("V.input(\"pressed\", {})", v[0]),
            ("Input", "isHeld") => format!("V.input(\"held\", {})", v[0]),
            ("Input", "isReleased") => format!("V.input(\"released\", {})", v[0]),
            ("Input", "axis") => format!("V.input_axis({})", v[0]),
            ("Grid", "filled") => {
                let tag = match &e.ty {
                    Type::Grid(item) => item.tag(),
                    _ => "any".to_string(),
                };
                // The start value may be nothing: every square then holds nothing.
                let start = self.value(&args[2].value);
                format!("V.grid({}, {}, {start}, {})", v[0], v[1], luau_text(&tag))
            }
            _ => unreachable!("the checker lets only known tools through"),
        }
    }

    /// `Maths.pi`, `Vector3.up`.
    pub(super) fn library_value(&self, lib: &str, name: &str) -> String {
        match (lib, name) {
            ("Vector3", "up") => "V.v3(0, 1, 0)".to_string(),
            ("Vector3", "forward") => "V.v3(0, 0, 1)".to_string(),
            ("Vector3", "right") => "V.v3(1, 0, 0)".to_string(),
            _ => "math.pi".to_string(),
        }
    }

    /// `at.y`
    pub(super) fn part(&mut self, of: &Expr, name: &str) -> String {
        let message = format!("{} is nothing, so its {name} can't be read.", shown(of));
        let v = self.checked(of, &message);
        format!("{v}.{name}")
    }

    /// `a + b`, `heading * 20`, `v / 2` and the like, between vectors and numbers.
    pub(super) fn vector_maths(&mut self, sign: &str, left: &Expr, right: &Expr) -> String {
        let (l, r) = (shown(left), shown(right));
        let a = self.checked(
            left,
            &format!("{l} is nothing, so it can't be used with {sign}."),
        );
        let b = self.checked(
            right,
            &format!("{r} is nothing, so it can't be used with {sign}."),
        );
        match sign {
            "+" => format!("V.vadd({a}, {b})"),
            "-" => format!("V.vsub({a}, {b})"),
            "*" if left.ty.is_vector() => format!("V.vmul({a}, {b})"),
            "*" => format!("V.vmul({b}, {a})"),
            _ => {
                let zero = format!(
                    "{r} is 0, and vectors can't be divided by 0. Ask first: \
                     `is {r} != 0? then {{ … }}`."
                );
                format!("V.vdiv({a}, {b}, {})", luau_text(&zero))
            }
        }
    }
}
