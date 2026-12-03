//! Checking game maths: vectors and their parts and tools, rotations, colours, and the tool
//! boxes `Maths`, `Random`, `Rotation`, `Grid` and `Vector3`.

use std::rc::Rc;

use super::values::{in_words, is_zero};
use super::Checker;
use crate::ast::{shown, Arg, Expr, ExprKind, Type};
use crate::mistake::Pos;

/// What each tool box holds, for mistakes.
fn library_holds(lib: &str) -> &'static str {
    match lib {
        "Maths" => {
            "`sqrt`, `pow`, `abs`, `sign`, `min`, `max`, `clamp`, `lerp`, `inverseLerp`, `remap`, \
             `moveTowards`, `wrap`, `sin`, `cos`, `atan2`, `noise` and `pi`"
        }
        "Random" => "`int`, `float`, `chance`, `pick`, `weighted`, `direction` and `seed`",
        "Vector3" => "the directions `up`, `forward` and `right`",
        "Rotation" => "`lookAt`",
        "Grid" => "`filled`",
        _ => "no ready-made values: write the one you need, like `[0, 1]`",
    }
}

impl Checker<'_> {
    /// `a + b`, `a - b`, `v * 2`, `2 * v` and `v / 2`, where one side is a vector.
    pub(super) fn vector_maths(&mut self, sign: &str, left: &Expr, right: &Expr) -> (Type, bool) {
        let (l, r) = (shown(left), shown(right));
        let number = |t: &Type| matches!(t, Type::Int | Type::Float | Type::Unknown);
        let message = match (&left.ty, &right.ty) {
            (a, b) if a.is_vector() && b.is_vector() => {
                if a != b {
                    format!(
                        "`{l}` is {} and `{r}` is {}: `{sign}` works between two vectors of the \
                         same size.",
                        a.plain(),
                        b.plain()
                    )
                } else if sign == "+" || sign == "-" {
                    return (a.clone(), false);
                } else {
                    format!(
                        "`{sign}` scales a vector by a number, like `{l} {sign} 2`. To see how \
                         alike two directions are, write `{l}.dot({r})`."
                    )
                }
            }
            (a, b) if sign == "%" && (a.is_vector() || b.is_vector()) => {
                let v = if a.is_vector() { &l } else { &r };
                format!(
                    "`%` works on numbers, not vectors. To count round in a circle, use it on a \
                     part: `{v}.x % 2`."
                )
            }
            (v, n) if v.is_vector() && number(n) => {
                if sign == "*" || sign == "/" {
                    if sign == "/" && is_zero(right) {
                        self.mistakes.add(
                            right.pos,
                            "Vectors can't be divided by 0. Divide by another number.",
                        );
                    }
                    return (v.clone(), false);
                }
                format!(
                    "`{sign}` works between two vectors, and `{r}` is a number. To move along one \
                     direction, use a vector: `{l} {sign} [0, {r}, 0]`, or scale with `*`."
                )
            }
            (n, v) if v.is_vector() && number(n) => {
                if sign == "*" {
                    return (v.clone(), false);
                }
                format!(
                    "A number and a vector only go together with `*`, to scale it: `{r} * {l}`."
                )
            }
            (Type::Unknown, _) | (_, Type::Unknown) => return (Type::Unknown, false),
            (a, b) => {
                let (other, ty) = if a.is_vector() { (&r, b) } else { (&l, a) };
                format!(
                    "Vectors go with other vectors in `+` and `-`, and with numbers in `*` and \
                     `/`, and `{other}` is {}.",
                    ty.plain()
                )
            }
        };
        self.mistakes.add(left.pos, message);
        (Type::Unknown, false)
    }

    /// `at.y`: a vector's part, as a `float`. `None` when `of` isn't a vector, rotation or
    /// colour, so something else can look at it.
    pub(super) fn vector_part(
        &mut self,
        e: &mut Expr,
        name: &str,
        name_pos: Pos,
    ) -> Option<(Type, bool)> {
        let ExprKind::Field { of, .. } = &mut e.kind else {
            return None;
        };
        let s = shown(of);
        let parts: &[&str] = match of.ty {
            Type::Vector2 => &["x", "y"],
            Type::Vector3 => &["x", "y", "z"],
            Type::Rotation | Type::Colour => {
                let message = if of.ty == Type::Rotation {
                    "A rotation's degrees can't be read one by one in this version of Veer. To \
                     keep them at hand, keep them in a `Vector3` as well."
                } else {
                    "A colour's numbers can't be read one by one in this version of Veer. To \
                     keep them at hand, keep them in `float`s as well."
                };
                self.mistakes.add(name_pos, message);
                return Some((Type::Unknown, false));
            }
            _ => return None,
        };
        if !parts.contains(&name) {
            let list: Vec<String> = parts.iter().map(|p| format!("`{p}`")).collect();
            let message = if crate::words::TOOLS.contains(&name) {
                format!("`{name}` is a tool, used with brackets: `{s}.{name}()`.")
            } else {
                format!(
                    "{} has the parts {}: `{s}.{}`.",
                    a_vector(&of.ty),
                    in_words(&list, "and"),
                    parts[0]
                )
            };
            self.mistakes.add(name_pos, message);
            return Some((Type::Unknown, false));
        }
        let of = std::mem::replace(of, Box::new(Expr::new(ExprKind::Nothing, e.pos)));
        e.kind = ExprKind::Part {
            of,
            name: name.to_string(),
        };
        Some((Type::Float, false))
    }

    /// `at.y: 0;` or `at.y +: 1;`: the vector's holder (a variable, a field or an item) gets
    /// a new vector with that part changed, since a vector is a value like a number.
    pub(super) fn set_part(
        &mut self,
        pos: Pos,
        target: &mut Expr,
        value: &mut Expr,
        short: Option<&'static str>,
    ) {
        let ExprKind::Part { of: holder, name } = &target.kind else {
            unreachable!("set_part() is only given a vector's part");
        };
        let s = shown(target);
        let h = shown(holder);
        let problem = self.holder_problem(holder, &s, name, "a vector", "a part");
        if let Some(problem) = problem {
            self.mistakes.add(pos, problem);
        }
        if let Some(sign) = short {
            let held = Expr {
                kind: ExprKind::Part {
                    of: Box::new(Expr {
                        kind: ExprKind::Held(h.clone()),
                        pos,
                        ty: holder.ty.clone(),
                        maybe_nothing: false,
                        name_at: pos,
                    }),
                    name: name.clone(),
                },
                pos,
                ty: Type::Float,
                maybe_nothing: false,
                name_at: pos,
            };
            let right = std::mem::replace(value, Expr::new(ExprKind::Nothing, pos));
            *value = Expr::new(
                ExprKind::Binary {
                    sign: crate::ast::short_sign(sign),
                    left: Box::new(held),
                    right: Box::new(right),
                },
                pos,
            );
        }
        self.expr(value, Some(Type::Float));
        self.not_a_range(value);
        self.fit(&Type::Float, value, &format!("`{s}`"));
    }

    /// A tool used on a vector: `at.length()`, `a.distanceTo(b)`.
    pub(super) fn vector_tool(
        &mut self,
        of: &mut Expr,
        name: &str,
        args: &mut [Expr],
        pos: Pos,
    ) -> (Type, bool) {
        let ty = of.ty.clone();
        let s = shown(of);
        // The values each tool takes (`V` for a vector of the same size, `N` for a number),
        // and what it gives back (`V` for a vector of the same size).
        let (takes, gives): (&str, Type) = match name {
            "length" => ("", Type::Float),
            "normalized" => ("", ty.clone()),
            "distanceTo" | "dot" | "angleTo" => ("V", Type::Float),
            "cross" if ty == Type::Vector3 => ("V", Type::Vector3),
            "lerp" | "moveTowards" => ("VN", ty.clone()),
            "cross" => {
                self.mistakes.add(
                    pos,
                    format!(
                        "`.cross()` gives the direction at right angles to two directions, which \
                         needs three parts: use `Vector3`s. `{s}` is a `Vector2`."
                    ),
                );
                return (Type::Unknown, false);
            }
            _ => {
                for arg in args.iter_mut() {
                    self.expr(arg, None);
                }
                let message = if ["x", "y", "z"].contains(&name) {
                    format!("A vector's parts are read without brackets: `{s}.{name}`.")
                } else {
                    format!(
                        "Veer has no tool called `.{name}()` for vectors. Their tools: \
                         `length`, `normalized`, `distanceTo`, `dot`, `cross`, `lerp`, \
                         `moveTowards` and `angleTo`; their parts are `x`, `y` and `z`."
                    )
                };
                self.mistakes.add(pos, message);
                return (Type::Unknown, false);
            }
        };
        let example = match name {
            "lerp" => format!("`{s}.lerp(target, 0.5)`"),
            "moveTowards" => format!("`{s}.moveTowards(target, 2)`"),
            _ if takes.is_empty() => format!("`{s}.{name}()`"),
            _ => format!("`{s}.{name}(other)`"),
        };
        self.tool_values(&format!(".{name}"), takes, &ty, args, pos, &example);
        (gives, false)
    }

    /// The values given to a vector's tool, or to a tool box's: `V` a vector of type `vector`,
    /// `N` a number, `I` a whole number, `3` a `Vector3`. `name` is the tool as written
    /// without its brackets: `.length`, `Maths.sqrt`.
    fn tool_values(
        &mut self,
        name: &str,
        takes: &str,
        vector: &Type,
        args: &mut [Expr],
        pos: Pos,
        example: &str,
    ) -> bool {
        let wanted = takes.chars().count();
        if args.len() != wanted {
            let message = match wanted {
                0 => format!("`{name}()` takes no values: write {example}."),
                1 => format!("`{name}()` takes one value, as in {example}."),
                n => format!("`{name}()` takes {n} values, as in {example}."),
            };
            self.mistakes.add(pos, message);
            for arg in args.iter_mut() {
                self.expr(arg, None);
            }
            return false;
        }
        for (arg, kind) in args.iter_mut().zip(takes.chars()) {
            let want = match kind {
                'V' => vector.clone(),
                '3' => Type::Vector3,
                'I' => Type::Int,
                _ => Type::Float,
            };
            self.expr(arg, Some(want.clone()));
            self.not_a_range(arg);
            if kind == 'N' && matches!(arg.ty, Type::Int | Type::Float) {
                continue;
            }
            self.fit(&want, arg, &format!("The value in `{name}()`"));
        }
        true
    }

    /// A tool used on a rotation or a colour: `facing.forward()`.
    pub(super) fn rotation_tool(
        &mut self,
        of: &mut Expr,
        name: &str,
        args: &mut [Expr],
        pos: Pos,
    ) -> (Type, bool) {
        let s = shown(of);
        if of.ty == Type::Rotation && name == "forward" {
            let example = format!("`{s}.forward()`");
            self.tool_values(".forward", "", &Type::Rotation, args, pos, &example);
            return (Type::Vector3, false);
        }
        for arg in args.iter_mut() {
            self.expr(arg, None);
        }
        let message = if of.ty == Type::Rotation {
            format!(
                "Veer has no tool called `.{name}()` for rotations. A rotation has \
                 `.forward()`, the direction it faces: `{s}.forward()`."
            )
        } else {
            format!(
                "Veer has no tool called `.{name}()` for colours: a colour has no tools in this \
                 version of Veer. To change one, give it a new colour: `{s}: [1, 0.5, 0];`."
            )
        };
        self.mistakes.add(pos, message);
        (Type::Unknown, false)
    }

    /// A tool from a tool box: `Maths.sqrt(16)`, `Random.int(1, 6)`, `Grid.filled(20, 10, 0)`,
    /// `Rotation.lookAt(at, target)`.
    pub(super) fn library_call(
        &mut self,
        e: &mut Expr,
        lib: &'static str,
        expect: Option<Type>,
        as_value: bool,
    ) -> (Type, bool) {
        let pos = e.pos;
        let ExprKind::Tool { name, args, .. } = &mut e.kind else {
            unreachable!("library_call() is only given tools");
        };
        let name = name.clone();
        if let Some((arg_name, at)) = args.iter().find_map(|a| a.name.clone()) {
            self.mistakes.add(
                at,
                format!("`{lib}.{name}()` doesn't take named values: leave out `{arg_name}:`."),
            );
            for arg in args.iter_mut() {
                self.expr(&mut arg.value, None);
            }
            return (Type::Unknown, false);
        }
        let mut values: Vec<Expr> = args.iter().map(|a| a.value.clone()).collect();
        let result = if (lib, name.as_str()) == ("Random", "seed") {
            self.random_seed(&mut values, pos, as_value)
        } else {
            self.library_tool(lib, &name, &mut values, pos, expect)
        };
        for (arg, checked) in args.iter_mut().zip(values) {
            *arg = Arg {
                name: None,
                written_name: arg.written_name.take(),
                value: checked,
            };
        }
        result
    }

    /// `Random.seed(42);`: random numbers repeat from there on. It gives nothing back.
    fn random_seed(&mut self, args: &mut [Expr], pos: Pos, as_value: bool) -> (Type, bool) {
        let example = "`Random.seed(42);`".to_string();
        self.tool_values("Random.seed", "I", &Type::Vector3, args, pos, &example);
        if as_value {
            self.mistakes.add(
                pos,
                "`Random.seed( … )` gives nothing back, so it can't be used as a value: write it \
                 on a line of its own, like `Random.seed(42);`.",
            );
        }
        (Type::Unknown, false)
    }

    fn library_tool(
        &mut self,
        lib: &'static str,
        name: &str,
        args: &mut [Expr],
        pos: Pos,
        expect: Option<Type>,
    ) -> (Type, bool) {
        let call = format!("{lib}.{name}");
        // Numbers in, and a number out: an `int` when every value is an `int`.
        let maths = |takes: &'static str, whole_if_all_int: bool, gives: Type| {
            (takes, whole_if_all_int, gives)
        };
        let shape = match (lib, name) {
            ("Maths", "sqrt") => Some(maths("N", false, Type::Float)),
            ("Maths", "pow") => Some(maths("NN", true, Type::Float)),
            ("Maths", "abs") => Some(maths("N", true, Type::Float)),
            ("Maths", "sign") => Some(maths("N", false, Type::Int)),
            ("Maths", "min" | "max") => Some(maths("NN", true, Type::Float)),
            ("Maths", "clamp") => Some(maths("NNN", true, Type::Float)),
            ("Maths", "lerp") => Some(maths("NNN", false, Type::Float)),
            ("Maths", "inverseLerp") => Some(maths("NNN", false, Type::Float)),
            ("Maths", "remap") => Some(maths("NNNNN", false, Type::Float)),
            // One, two or three numbers: smooth noise along a line, across a plane, or through
            // a space.
            ("Maths", "noise") if (1..=3).contains(&args.len()) => {
                Some(maths(&"NNN"[..args.len()], false, Type::Float))
            }
            ("Maths", "moveTowards") => Some(maths("NNN", true, Type::Float)),
            ("Maths", "wrap") => Some(maths("II", false, Type::Int)),
            ("Maths", "sin" | "cos") => Some(maths("N", false, Type::Float)),
            ("Maths", "atan2") => Some(maths("NN", false, Type::Float)),
            ("Random", "int") => Some(maths("II", false, Type::Int)),
            ("Random", "float") => Some(maths("", false, Type::Float)),
            ("Random", "chance") => Some(maths("N", false, Type::Bool)),
            ("Random", "direction") => Some(maths("", false, Type::Vector3)),
            ("Rotation", "lookAt") => Some(maths("33", false, Type::Rotation)),
            _ => None,
        };
        if let Some((takes, whole_if_all_int, gives)) = shape {
            let example = library_example(lib, name);
            let ok = self.tool_values(&call, takes, &Type::Vector3, args, pos, &example);
            let all_int = args.iter().all(|a| a.ty == Type::Int);
            if ok && whole_if_all_int && all_int {
                return (Type::Int, false);
            }
            return (gives, false);
        }
        match (lib, name) {
            ("Maths", "noise") => {
                self.mistakes.add(
                    pos,
                    "`Maths.noise()` takes one, two or three numbers: where along a line \
                     (`Maths.noise(x)`), across a plane (`Maths.noise(x, y)`) or through a space \
                     (`Maths.noise(x, y, z)`).",
                );
                for arg in args.iter_mut() {
                    self.expr(arg, None);
                }
                (Type::Unknown, false)
            }
            ("Random", "weighted") => self.random_weighted(args, pos),
            ("Random", "pick") => {
                if args.len() != 1 {
                    self.mistakes.add(
                        pos,
                        "`Random.pick()` takes one array, and picks one of its items: \
                         `Random.pick(loot)`.",
                    );
                    for arg in args.iter_mut() {
                        self.expr(arg, None);
                    }
                    return (Type::Unknown, true);
                }
                self.expr(&mut args[0], None);
                self.not_a_range(&args[0]);
                match &args[0].ty {
                    Type::Array(item) => ((**item).clone(), true),
                    Type::Unknown => (Type::Unknown, true),
                    other => {
                        self.mistakes.add(
                            args[0].pos,
                            format!(
                                "`Random.pick()` picks one item from an array, and `{}` is {}. \
                                 Give it an array, like `Random.pick(loot)`.",
                                shown(&args[0]),
                                other.plain()
                            ),
                        );
                        (Type::Unknown, true)
                    }
                }
            }
            ("Grid", "filled") => {
                let example = "`Grid(int) tiles: Grid.filled(20, 10, 0);`";
                if args.len() != 3 {
                    self.mistakes.add(
                        pos,
                        format!(
                            "`Grid.filled()` takes the grid's width, its height and the value \
                             every square starts with: {example}"
                        ),
                    );
                    for arg in args.iter_mut() {
                        self.expr(arg, None);
                    }
                    return (Type::Unknown, false);
                }
                for (size, what) in args.iter_mut().zip(["A grid's width", "A grid's height"]) {
                    self.expr(size, Some(Type::Int));
                    self.not_a_range(size);
                    self.fit(&Type::Int, size, what);
                }
                let item = match expect {
                    Some(Type::Grid(item)) if *item != Type::Unknown => Some((*item).clone()),
                    _ => None,
                };
                let start = &mut args[2];
                self.expr(start, item.clone());
                self.not_a_range(start);
                let item = match item {
                    Some(item) => {
                        self.fit(&item, start, "What every square starts with");
                        item
                    }
                    None if start.ty == Type::Nothing => {
                        self.mistakes.add(
                            start.pos,
                            format!(
                                "`Grid.filled()` with `nothing` in every square needs to know \
                                 what its squares will hold: make a variable with its type, like \
                                 {example}."
                            ),
                        );
                        Type::Unknown
                    }
                    None if start.ty == Type::Any => {
                        self.mistakes.add(
                            start.pos,
                            format!(
                                "`{}` could be of any type, so the grid can't know what its \
                                 squares hold. Make a variable with its type, like {example}.",
                                shown(start)
                            ),
                        );
                        Type::Unknown
                    }
                    None => start.ty.clone(),
                };
                (Type::Grid(Rc::new(item)), false)
            }
            _ => {
                for arg in args.iter_mut() {
                    self.expr(arg, None);
                }
                let holds = library_holds(lib);
                let message = if matches!(
                    (lib, name),
                    ("Maths", "pi") | ("Vector3", "up" | "forward" | "right")
                ) {
                    format!("`{lib}.{name}` is a value, used without brackets: `{lib}.{name}`.")
                } else if matches!(lib, "Vector2" | "Vector3" | "Colour" | "Color") {
                    format!("`{lib}` has no tools: it has {holds}.")
                } else {
                    format!("`{lib}` has no tool called `{name}`. It holds {holds}.")
                };
                self.mistakes.add(pos, message);
                (Type::Unknown, false)
            }
        }
    }

    /// `Maths.pi`, `Vector3.up`: a ready-made value from a tool box.
    pub(super) fn library_value(
        &mut self,
        e: &mut Expr,
        lib: &'static str,
        name: &str,
        name_pos: Pos,
    ) -> (Type, bool) {
        let ty = match (lib, name) {
            ("Maths", "pi") => Type::Float,
            ("Vector3", "up" | "forward" | "right") => Type::Vector3,
            _ => {
                let holds = library_holds(lib);
                let message = if holds.contains(&format!("`{name}`")) {
                    format!(
                        "`{lib}.{name}` is a tool, used with brackets: {}.",
                        library_example(lib, name)
                    )
                } else if matches!(lib, "Vector2" | "Colour" | "Color") {
                    format!("`{lib}` has {holds}.")
                } else {
                    format!("`{lib}` has no `{name}`. It holds {holds}.")
                };
                self.mistakes.add(name_pos, message);
                return (Type::Unknown, false);
            }
        };
        e.kind = ExprKind::LibValue {
            lib,
            name: name.to_string(),
        };
        (ty, false)
    }
}

impl Checker<'_> {
    /// `Random.weighted(["sword": 1, "apple": 5])`: one of the array's keys, each as likely as
    /// its number says. The numbers can't be below 0; one written out below 0 is a mistake.
    fn random_weighted(&mut self, args: &mut [Expr], pos: Pos) -> (Type, bool) {
        let example = "`Random.weighted([\"sword\": 1, \"apple\": 5])`";
        if args.len() != 1 {
            self.mistakes.add(
                pos,
                format!(
                    "`Random.weighted()` takes one array of numbers, and picks one of its keys, \
                     as likely as its number says: {example}."
                ),
            );
            for arg in args.iter_mut() {
                self.expr(arg, None);
            }
            return (Type::Key, true);
        }
        let numbers = Type::Array(Rc::new(Type::Float));
        let wanted = match &args[0].kind {
            ExprKind::List(_) => Some(numbers),
            _ => None,
        };
        self.expr(&mut args[0], wanted);
        self.not_a_range(&args[0]);
        let s = shown(&args[0]);
        match &args[0].ty {
            Type::Array(item) if matches!(**item, Type::Int | Type::Float) => {
                if let Some(at) = written_below_zero(&args[0]) {
                    self.mistakes.add(
                        at,
                        format!(
                            "`Random.weighted()` picks each key as likely as its number says, \
                             and a number below 0 can't say that. Give each a number of 0 or \
                             more (0 is never picked): {example}."
                        ),
                    );
                }
            }
            Type::Unknown => {}
            other => {
                let what = match other {
                    Type::Array(_) => format!("an `{}`", other.word()),
                    _ => other.plain(),
                };
                self.mistakes.add(
                    args[0].pos,
                    format!(
                        "`Random.weighted()` picks one key from an array of numbers, each as \
                         likely as its number says, and `{s}` is {what}. Give it an \
                         `Array(int)` or `Array(float)`: {example}."
                    ),
                );
            }
        }
        (Type::Key, true)
    }
}

/// Where a number written out below 0 is, in an array written out.
fn written_below_zero(array: &Expr) -> Option<Pos> {
    let below = |e: &Expr| match &e.kind {
        ExprKind::Unary { sign: "-", value } => {
            matches!(value.kind, ExprKind::Int(_) | ExprKind::Float(_)) && !is_zero(value)
        }
        _ => false,
    };
    match &array.kind {
        ExprKind::List(items) => items.iter().find(|i| below(&i.value)).map(|i| i.value.pos),
        _ => None,
    }
}

/// "A `Vector2`" or "A `Vector3`".
fn a_vector(ty: &Type) -> String {
    format!("A `{}`", ty.word())
}

/// How a tool from a tool box is used, for mistakes.
fn library_example(lib: &str, name: &str) -> String {
    let example = match (lib, name) {
        ("Maths", "sqrt") => "Maths.sqrt(16)",
        ("Maths", "pow") => "Maths.pow(2, 3)",
        ("Maths", "abs") => "Maths.abs(-3)",
        ("Maths", "sign") => "Maths.sign(-3)",
        ("Maths", "min") => "Maths.min(a, b)",
        ("Maths", "max") => "Maths.max(a, b)",
        ("Maths", "clamp") => "Maths.clamp(x, 0, 10)",
        ("Maths", "lerp") => "Maths.lerp(a, b, 0.5)",
        ("Maths", "inverseLerp") => "Maths.inverseLerp(0, 100, hp)",
        ("Maths", "remap") => "Maths.remap(hp, 0, 100, 0, 1)",
        ("Maths", "noise") => "Maths.noise(x, y)",
        ("Random", "weighted") => "Random.weighted([\"sword\": 1, \"apple\": 5])",
        ("Maths", "moveTowards") => "Maths.moveTowards(now, target, 2)",
        ("Maths", "wrap") => "Maths.wrap(i, 5)",
        ("Maths", "sin") => "Maths.sin(30)",
        ("Maths", "cos") => "Maths.cos(60)",
        ("Maths", "atan2") => "Maths.atan2(y, x)",
        ("Random", "int") => "Random.int(1, 6)",
        ("Random", "float") => "Random.float()",
        ("Random", "chance") => "Random.chance(0.25)",
        ("Random", "pick") => "Random.pick(loot)",
        ("Random", "direction") => "Random.direction()",
        ("Random", "seed") => "Random.seed(42)",
        ("Rotation", "lookAt") => "Rotation.lookAt(at, target)",
        ("Grid", "filled") => "Grid.filled(20, 10, 0)",
        _ => return format!("`{lib}.{name}( … )`"),
    };
    format!("`{example}`")
}
