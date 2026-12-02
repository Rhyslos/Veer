//! The Luau writer turns a checked program into Luau.
//!
//! Each statement goes on the same line number it had in the Veer file, so when Luau stops
//! with a problem, the line it names is the Veer line.
//!
//! The written program has this shape, so a method can be called above the line it's written
//! on, and can use variables made anywhere at the top of the file:
//!
//! ```text
//! local V = ...; local v_lives, v_greet; local P = {}; P[#P + 1] = function()
//!   …the top of the file, up to the first method…
//! end; v_greet = function(v_who)
//!   …the method…
//! end; P[#P + 1] = function()
//!   …the top of the file again…
//! end; for _, p in P do p() end
//! ```
//!
//! States are made the same way as methods, between the pieces (`end; v_Mood = V.state(…);
//! P[#P + 1] = function()`), so every line can use them, wherever they're written. Each option
//! is a table of its own, found by its path: `v_GameState["ActiveGame.Combat"]`.
//!
//! Modules are made the same way too, each a table in `C` (`C.Dog`) holding its methods, with
//! the code that gives a new one its fields. Once every module is made, `V.ready(C)` joins each
//! to the module it's built on, and the one-of-a-kind modules are made, before the pieces run.
//!
//! Every name from the Veer program gets `v_` in front, so none can clash with Luau's own
//! words or the runtime's `V`. `statements.rs` writes statements; `values.rs` writes values;
//! `modules.rs` writes modules and what's done with them; `data.rs` writes data blocks and
//! `attach`; `time.rs` writes what reacts over time.
//!
//! The pieces of top-level code run inside `V.begin(…)`, as the game's first task, so the top
//! of the file can wait: `end; V.ready(C); V.begin(function() for _, p in P do p() end end)`.
//!
//! Data blocks' shapes are made at the very start (`local D = {}; D.Move = V.shape(…);`), and
//! each `attach` between the pieces, like a state, into `A`.

mod arrays;
mod data;
mod maths;
mod modules;
mod statements;
mod time;
mod values;

use std::collections::HashSet;
use std::fmt::Write as _;

use crate::ast::{Program, Statement};

/// The helpers a translated program needs, as Luau. Run it first, giving it a function that
/// shows text; it gives back the helpers, which the program takes as its one value.
///
/// It's kept in nine files, joined into one: `runtime.luau` (nothing, numbers, text, states
/// and modules), `arrays.luau` (arrays and grids), `maths.luau` (vectors, rotations, colours,
/// `Maths` and `Random`), `data.luau` (data blocks), `kinds.luau` (showing, comparing and
/// checking values of any type), `work.luau` (waiting code, and where work belongs),
/// `events.luau` (events and links),
/// `react.luau` (`update`, `enter`, `exit` and state changes) and `time.luau` (timers,
/// cooldowns, tweens and the frame loop).
///
/// The program runs its top-level code when called (until that code first waits). After
/// that, each frame of the game is `V.frame(delta)`, with `delta` the seconds since the last
/// one, and `V.status()` says whether anything is left to happen: `"busy"`, `"done"`, or
/// `"stuck"` with a message. `veer run` does this; an engine calls `V.frame` once a frame.
pub const RUNTIME: &str = concat!(
    include_str!("runtime.luau"),
    "\n",
    include_str!("arrays.luau"),
    "\n",
    include_str!("maths.luau"),
    "\n",
    include_str!("data.luau"),
    "\n",
    include_str!("kinds.luau"),
    "\n",
    include_str!("work.luau"),
    "\n",
    include_str!("events.luau"),
    "\n",
    include_str!("react.luau"),
    "\n",
    include_str!("time.luau"),
    "\nreturn V\n"
);

/// Luau lets a function see at most 200 variables from outside it. Past this many names at
/// the top of a file, they're kept in a table instead (`T.v_lives`), which has no limit.
const MOST_TOP_LOCALS: usize = 150;

/// The program as Luau. It takes the runtime's helpers as its value (`...`).
pub fn write(program: &Program) -> String {
    let top: Vec<&str> = program
        .statements
        .iter()
        .filter_map(|s| match s {
            Statement::Declare(d) => Some(d.name.as_str()),
            Statement::Method(m) => Some(m.name.as_str()),
            Statement::State(d) => Some(d.name.as_str()),
            Statement::Module(d) if d.one_of_a_kind => Some(d.name.as_str()),
            _ => None,
        })
        .collect();
    let modules: Vec<&crate::ast::ModuleDef> = program
        .statements
        .iter()
        .filter_map(|s| match s {
            Statement::Module(d) => Some(d),
            _ => None,
        })
        .collect();
    let mut writer = Writer {
        lines: Vec::new(),
        in_table: top.len() > MOST_TOP_LOCALS,
        top: top.iter().map(|s| s.to_string()).collect(),
        hidden: 0,
        depth: 0,
        held: None,
        line: 1,
        marked: false,
        in_module: false,
        in_function: false,
    };
    let mut start = String::from("local V = ...;");
    if !modules.is_empty() {
        start.push_str(" local C = {};");
    }
    let shapes: Vec<String> = program
        .statements
        .iter()
        .filter_map(|s| match s {
            Statement::Data(d) => Some(Writer::shape(d)),
            _ => None,
        })
        .collect();
    if !shapes.is_empty() {
        let _ = write!(start, " local D = {{}}; {}", shapes.join(" "));
    }
    if program
        .statements
        .iter()
        .any(|s| matches!(s, Statement::Attach(_)))
    {
        start.push_str(" local A = {};");
    }
    if writer.in_table {
        start.push_str(" local T = {};");
    } else if !top.is_empty() {
        let names: Vec<String> = top.iter().map(|n| format!("v_{n}")).collect();
        let _ = write!(start, " local {};", names.join(", "));
    }
    start.push_str(" local P = {}; P[#P + 1] = function()");
    writer.put(1, &start);
    for statement in &program.statements {
        match statement {
            Statement::Method(m) => writer.method(m),
            Statement::State(d) => writer.state(d),
            Statement::Module(d) => writer.module(d),
            Statement::Attach(a) => writer.attach(a),
            other => writer.statement(other),
        }
    }
    let mut last = String::from("end;");
    if !modules.is_empty() {
        last.push_str(" V.ready(C);");
    }
    last.push_str(" V.begin(function()");
    for d in modules.iter().filter(|d| d.one_of_a_kind) {
        let _ = write!(last, " {} = V.new(C.{});", writer.name(&d.name), d.name);
    }
    last.push_str(" for _, p in P do p() end end)");
    writer.put(program.end_line, &last);
    let mut out = writer.lines.join("\n");
    out.push('\n');
    out
}

struct Writer {
    lines: Vec<String>,
    /// Names made at the top of the file.
    top: HashSet<String>,
    /// Whether top names are kept in the table `T`.
    in_table: bool,
    /// How many hidden names have been made, so each is new.
    hidden: usize,
    /// How deep in blocks and methods the writer is: 0 at the top of the file.
    depth: usize,
    /// The local holding a module already worked out, for `pet.hp +: 1;`.
    held: Option<String>,
    /// The line the statement being written starts on, so a block made on the spot inside it
    /// can put each of its own statements on its own line.
    line: usize,
    /// Whether the function being written sends events, so it noted where its own start
    /// (`_m`) and has them heard before each `return`.
    marked: bool,
    /// Whether the code being written is a module's, where `self` is that module.
    in_module: bool,
    /// Whether the code being written is inside a function (a method, `update`, a timer's
    /// block…) rather than at the top of the file.
    in_function: bool,
}

impl Writer {
    /// Adds Luau to a line, after anything already on it. Text running over several lines
    /// (a block made on the spot) goes on to the lines after.
    fn put(&mut self, line: usize, text: &str) {
        for (i, piece) in text.split('\n').enumerate() {
            let line = line + i;
            if self.lines.len() < line {
                self.lines.resize(line, String::new());
            }
            if piece.is_empty() {
                continue;
            }
            let out = &mut self.lines[line - 1];
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(piece);
        }
    }

    /// A writer for a block made on the spot, sharing this one's names.
    fn inner(&self, line: usize) -> Writer {
        Writer {
            lines: Vec::new(),
            top: self.top.clone(),
            in_table: self.in_table,
            hidden: self.hidden,
            depth: self.depth + 1,
            held: None,
            line,
            marked: false,
            in_module: self.in_module,
            in_function: true,
        }
    }

    /// A Veer name as Luau.
    fn name(&self, name: &str) -> String {
        if self.in_table && self.top.contains(name) {
            format!("T.v_{name}")
        } else {
            format!("v_{name}")
        }
    }

    /// A new hidden name, for the writer's own use: `_c1`.
    fn hidden(&mut self, start: &str) -> String {
        self.hidden += 1;
        format!("_{start}{}", self.hidden)
    }
}

/// Text as a Luau string. Anything but plain printable letters is written as its bytes
/// (`\195\169` for é), which Luau reads back exactly.
fn luau_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for byte in text.bytes() {
        match byte {
            b'"' | b'\\' => {
                out.push('\\');
                out.push(byte as char);
            }
            b' '..=b'~' => out.push(byte as char),
            _ => {
                let _ = write!(out, "\\{byte:03}");
            }
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn statements_keep_their_lines() {
        let luau = crate::translate("\n\nprint(1); print(\"a\");\nend").unwrap();
        let lines: Vec<&str> = luau.lines().collect();
        assert!(lines[0].starts_with("local V = ...;"));
        assert_eq!(lines[2], "V.print(V.int_text(1)); V.print(\"a\");");
        assert_eq!(
            lines[3],
            "end; V.begin(function() for _, p in P do p() end end)"
        );
    }

    #[test]
    fn statements_on_the_first_line_follow_the_start() {
        let luau = crate::translate("print(1.5); end").unwrap();
        assert_eq!(
            luau,
            "local V = ...; local P = {}; P[#P + 1] = function() V.print(V.float_text(1.5)); \
             end; V.begin(function() for _, p in P do p() end end)\n"
        );
    }

    #[test]
    fn awkward_text_is_written_as_bytes() {
        let luau = crate::translate("print(\"é\\\"\\\\\t\");\nend").unwrap();
        assert!(luau.contains(r#""\195\169\"\\\009""#), "{luau}");
    }

    #[test]
    fn names_get_a_mark_in_front() {
        let luau = crate::translate("int end_: 1;\nprint(end_);\nend").unwrap();
        assert!(luau.contains("local v_end_;"), "{luau}");
        assert!(luau.contains("v_end_ = 1;"), "{luau}");
    }

    #[test]
    fn states_are_made_between_the_pieces() {
        let luau =
            crate::translate("state S = [A, B [C]];\nS s: S.B.C;\nprint(s in S.B);\nend").unwrap();
        let lines: Vec<&str> = luau.lines().collect();
        assert!(
            lines[0].ends_with(
                "end; v_S = V.state(\"S\", {\"A\", \"B\", \"B.C\"}); P[#P + 1] = function()"
            ),
            "{luau}"
        );
        assert_eq!(lines[1], "v_s = v_S[\"B.C\"];");
        assert_eq!(lines[2], "V.print(V.bool_text(V.inside(V.n(v_s, \"s is nothing, so it isn't any option, and can't be inside S.B. Ask first: `is s != nothing && s in S.B?`.\"), v_S[\"B\"])));");
    }

    #[test]
    fn a_one_line_check_on_a_name_asks_about_nothing_once() {
        let luau =
            crate::translate("state S = [A, B [C]];\nS s: S.A;\nint n: s is? A: 1 | B: 2;\nend")
                .unwrap();
        let line = luau.lines().nth(2).unwrap();
        assert!(
            line.starts_with("v_n = (if V.n(v_s, ")
                && line.contains(") == v_S[\"A\"] then 1 else 2);"),
            "{line}"
        );
    }

    #[test]
    fn modules_are_made_between_the_pieces() {
        let source = "module Dog {\n    has { int hp: 3; }\n    method bark() { print(hp); }\n}\n\
                      module Game { }\nDog d: new Dog;\nend";
        let luau = crate::translate(source).unwrap();
        let lines: Vec<&str> = luau.lines().collect();
        assert!(
            lines[0].starts_with("local V = ...; local C = {}; local v_Game, v_d;"),
            "{luau}"
        );
        assert!(lines[0].ends_with("end; do local M = V.module(\"Dog\", nil); C.Dog = M;"));
        assert_eq!(lines[1], "M.__own = function(self) self.v_hp = 3; end;");
        assert_eq!(
            lines[2],
            "M.v_bark = function(self) V.print(V.int_text(self.v_hp)); end;"
        );
        assert_eq!(lines[5], "v_d = V.new(C.Dog);");
        assert_eq!(
            lines[6],
            "end; V.ready(C); V.begin(function() v_Game = V.new(C.Game); for _, p in P do p() end \
             end)"
        );
    }

    #[test]
    fn a_block_over_several_lines_keeps_its_lines() {
        let source = "method int(int n) f: (int n) {\n    int m: n + 1;\n    return m;\n};\n\
                      print(f(1));\nend";
        let luau = crate::translate(source).unwrap();
        let lines: Vec<&str> = luau.lines().collect();
        assert!(lines[0].ends_with("v_f = function(v_n)"), "{luau}");
        assert!(
            lines[1].starts_with("local v_m = V.whole(V.n(v_n, "),
            "{luau}"
        );
        assert_eq!(lines[2], "do return v_m end;");
        assert_eq!(lines[3], "end;");
    }

    #[test]
    fn data_shapes_come_first_and_attach_goes_between_the_pieces() {
        let source = "attach M: S {\n    A: { n: 1 };\n    B: { n: 2 };\n}\nstate S = [A, B];\n\
                      data M { float n; }\nM m: { n: 3 };\nend";
        let luau = crate::translate(source).unwrap();
        let lines: Vec<&str> = luau.lines().collect();
        assert!(
            lines[0]
                .contains("local D = {}; D.M = V.shape(\"M\", {\"n\"}, {\"n\"}); local A = {};"),
            "{luau}"
        );
        assert!(lines[0].ends_with("end; do local _t1 = {};"), "{luau}");
        assert_eq!(
            lines[1],
            "local _d2 = setmetatable({v_n = 1}, D.M); _t1[\"A\"] = _d2;"
        );
        assert_eq!(lines[3], "A[\"S:M\"] = _t1; end; P[#P + 1] = function()");
        assert_eq!(lines[6], "v_m = setmetatable({v_n = 3}, D.M);");
    }

    #[test]
    fn a_value_deep_inside_is_changed_from_the_inside_out() {
        let source = "data Q { int y; }\ndata P { Q q; }\nP p: { q: { y: 1 } };\np.q.y +: 2;\nend";
        let luau = crate::translate(source).unwrap();
        let line = luau.lines().nth(3).unwrap();
        assert!(line.starts_with("do local _h1 = V.n(v_p, "), "{line}");
        assert!(line.contains("local _h2 = V.n(_h1.v_q, "), "{line}");
        assert!(
            line.contains(
                "v_p = V.dwith(_h1, \"v_q\", V.dwith(_h2, \"v_y\", V.whole(V.n(_h2.v_y, "
            ),
            "{line}"
        );
        assert!(line.ends_with(") + 2))); end;"), "{line}");
    }

    #[test]
    fn many_top_names_go_in_a_table() {
        let mut source = String::new();
        for i in 0..200 {
            source.push_str(&format!("int n{i}: {i};\n"));
        }
        source.push_str("print(n199);\nend");
        let luau = crate::translate(&source).unwrap();
        assert!(luau.contains("local T = {};"), "{luau}");
        assert!(luau.contains("T.v_n199 = 199;"));
    }
}
