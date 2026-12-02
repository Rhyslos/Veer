//! The Luau writer turns a checked program into Luau.
//!
//! Each statement goes on the same line number it had in the Veer file, so when Luau stops
//! with a problem, the line it names is the Veer line.

use std::fmt::Write as _;

use crate::ast::{Expr, ExprKind, Program, Statement, Type};

/// The helpers a translated program needs, as Luau. Run it first, giving it a function that
/// shows text; it gives back the helpers, which the program takes as its one value.
pub const RUNTIME: &str = include_str!("runtime.luau");

/// The program as Luau. It takes the runtime's helpers as its value (`...`).
pub fn write(program: &Program) -> String {
    let mut lines: Vec<String> = vec![String::from("local V = ...;")];
    for statement in &program.statements {
        let line = statement.pos().line;
        if lines.len() < line {
            lines.resize(line, String::new());
        }
        let text = &mut lines[line - 1];
        if !text.is_empty() {
            text.push(' ');
        }
        statement_text(statement, text);
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

fn statement_text(statement: &Statement, out: &mut String) {
    match statement {
        Statement::Print { values, .. } => {
            out.push_str("V.print(");
            for (i, value) in values.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                as_text(value, out);
            }
            out.push_str(");");
        }
    }
}

/// A value, turned into text the way Veer shows it.
fn as_text(e: &Expr, out: &mut String) {
    match e.ty {
        Type::Int => {
            out.push_str("V.int_text(");
            value(e, out);
            out.push(')');
        }
        Type::Float => {
            out.push_str("V.float_text(");
            value(e, out);
            out.push(')');
        }
        Type::Text => value(e, out),
        Type::Unknown => unreachable!("the checker gives every value a type"),
    }
}

fn value(e: &Expr, out: &mut String) {
    match &e.kind {
        ExprKind::Int { size, negative } => {
            let size = size.expect("the checker stops numbers too big to read");
            if *negative && size > 0 {
                out.push('-');
            }
            let _ = write!(out, "{size}");
        }
        // Rust writes a float so it reads back as exactly the same number: `1.5`, `1e20`.
        ExprKind::Float(f) => {
            let _ = write!(out, "{f:?}");
        }
        ExprKind::Text(t) => luau_text(t, out),
    }
}

/// Text as a Luau string. Anything but plain printable letters is written as its bytes
/// (`\195\169` for é), which Luau reads back exactly.
fn luau_text(text: &str, out: &mut String) {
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
}

#[cfg(test)]
mod tests {
    #[test]
    fn statements_keep_their_lines() {
        let luau = crate::translate("\n\nprint(1); print(\"a\");\nend").unwrap();
        let lines: Vec<&str> = luau.lines().collect();
        assert_eq!(lines[0], "local V = ...;");
        assert_eq!(lines[2], "V.print(V.int_text(1)); V.print(\"a\");");
    }

    #[test]
    fn statements_on_the_first_line_follow_the_start() {
        let luau = crate::translate("print(1.5); end").unwrap();
        assert_eq!(luau, "local V = ...; V.print(V.float_text(1.5));\n");
    }

    #[test]
    fn awkward_text_is_written_as_bytes() {
        let luau = crate::translate("print(\"é\\\"\\\\\t\");\nend").unwrap();
        assert!(luau.contains(r#""\195\169\"\\\009""#), "{luau}");
    }
}
