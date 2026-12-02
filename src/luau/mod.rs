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
//! Every name from the Veer program gets `v_` in front, so none can clash with Luau's own
//! words or the runtime's `V`. `statements.rs` writes statements; `values.rs` writes values.

mod statements;
mod values;

use std::collections::HashSet;
use std::fmt::Write as _;

use crate::ast::{Program, Statement};

/// The helpers a translated program needs, as Luau. Run it first, giving it a function that
/// shows text; it gives back the helpers, which the program takes as its one value.
pub const RUNTIME: &str = include_str!("runtime.luau");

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
            _ => None,
        })
        .collect();
    let mut writer = Writer {
        lines: Vec::new(),
        in_table: top.len() > MOST_TOP_LOCALS,
        top: top.iter().map(|s| s.to_string()).collect(),
        hidden: 0,
        depth: 0,
    };
    let mut start = String::from("local V = ...;");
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
            other => writer.statement(other),
        }
    }
    writer.put(program.end_line, "end; for _, p in P do p() end");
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
}

impl Writer {
    /// Adds Luau to a line, after anything already on it.
    fn put(&mut self, line: usize, text: &str) {
        if self.lines.len() < line {
            self.lines.resize(line, String::new());
        }
        let out = &mut self.lines[line - 1];
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(text);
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
        assert_eq!(lines[3], "end; for _, p in P do p() end");
    }

    #[test]
    fn statements_on_the_first_line_follow_the_start() {
        let luau = crate::translate("print(1.5); end").unwrap();
        assert_eq!(
            luau,
            "local V = ...; local P = {}; P[#P + 1] = function() V.print(V.float_text(1.5)); \
             end; for _, p in P do p() end\n"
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
