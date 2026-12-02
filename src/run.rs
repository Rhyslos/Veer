//! Running a program: translate it, then run the Luau with Luau itself (through mlua).

use std::io::Write;

use mlua::{Lua, Table};

use crate::luau::RUNTIME;
use crate::mistake::{as_text, Mistake};

/// Why a program didn't run to its end.
#[derive(Debug, PartialEq)]
pub enum Stop {
    /// Mistakes found before running: nothing was run.
    Mistakes(Vec<Mistake>),
    /// A problem while running, with the Veer line it happened on when that's known.
    Problem {
        line: Option<usize>,
        message: String,
    },
}

/// Runs a program, sending what it prints to `out`.
pub fn run(source: &str, out: &mut dyn Write) -> Result<(), Stop> {
    let luau = crate::translate(source).map_err(Stop::Mistakes)?;
    run_luau(&luau, out)
}

/// Runs a program already translated to Luau.
pub fn run_luau(luau: &str, out: &mut dyn Write) -> Result<(), Stop> {
    let lua = Lua::new();
    let result = lua.scope(|scope| {
        let write = scope.create_function_mut(|_, text: mlua::String| {
            out.write_all(&text.as_bytes())
                .map_err(mlua::Error::external)
        })?;
        let helpers: Table = lua.load(RUNTIME).set_name("=runtime").call(write)?;
        lua.load(luau).set_name("=program").call::<()>(helpers)
    });
    let flushed = out.flush();
    result.map_err(problem)?;
    flushed.map_err(|e| Stop::Problem {
        line: None,
        message: format!("What the program printed couldn't be shown: {e}."),
    })
}

/// What `veer run` shows when a program doesn't run to its end.
pub fn report(file: &str, stop: &Stop) -> String {
    match stop {
        Stop::Mistakes(mistakes) => format!("{}Nothing was run.\n", as_text(file, mistakes)),
        Stop::Problem {
            line: Some(line),
            message,
        } => format!("{file}, line {line}: {message}\nThe program stopped.\n"),
        Stop::Problem {
            line: None,
            message,
        } => format!("{file}: {message}\nThe program stopped.\n"),
    }
}

/// A problem Luau found, with the line taken out of its message (`program:3: …`).
fn problem(error: mlua::Error) -> Stop {
    let text = match &error {
        mlua::Error::RuntimeError(text) => text.clone(),
        mlua::Error::CallbackError { cause, .. } => cause.to_string(),
        mlua::Error::SyntaxError { message, .. } => {
            format!("Veer wrote Luau that Luau couldn't read, which is a bug in Veer: {message}")
        }
        other => other.to_string(),
    };
    // Luau adds where in its own workings it was; only the message matters to a Veer user.
    let text = text.split("\nstack traceback:").next().unwrap_or_default();
    let (line, message) = split_line(text);
    let message = if message.contains("stack overflow") {
        "A method kept calling itself and never stopped, so the program ran out of room. Make \
         sure a question in it leads to a `return` without calling itself again."
    } else {
        message
    };
    Stop::Problem {
        line,
        message: message.to_string(),
    }
}

fn split_line(text: &str) -> (Option<usize>, &str) {
    let Some(rest) = text.strip_prefix("program:") else {
        return (None, text);
    };
    let Some((number, message)) = rest.split_once(": ") else {
        return (None, text);
    };
    match number.parse() {
        Ok(line) => (Some(line), message),
        Err(_) => (None, text),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn printed(source: &str) -> String {
        let mut out = Vec::new();
        run(source, &mut out).unwrap();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn floats_always_show_their_point() {
        assert_eq!(printed("print(3.0, 0.5, -2.0);\nend"), "3.0 0.5 -2.0\n");
    }

    #[test]
    fn floats_show_up_to_15_digits() {
        assert_eq!(
            printed("print(0.333333333333333333);\nend"),
            "0.333333333333333\n"
        );
        assert_eq!(printed("print(0.1);\nend"), "0.1\n");
    }

    #[test]
    fn huge_floats_use_an_exponent_with_a_point() {
        assert_eq!(printed("print(100000000000000000000.0);\nend"), "1.0e+20\n");
    }

    #[test]
    fn the_biggest_ints_show_every_digit() {
        assert_eq!(
            printed("print(9007199254740991, -9007199254740991);\nend"),
            "9007199254740991 -9007199254740991\n"
        );
    }

    #[test]
    fn a_problem_while_running_names_the_veer_line() {
        let mut out = Vec::new();
        let stop = run_luau("local V = ...;\n\nerror(\"boom\")\n", &mut out).unwrap_err();
        assert_eq!(
            stop,
            Stop::Problem {
                line: Some(3),
                message: "boom".into()
            }
        );
        assert_eq!(
            report("a.vr", &stop),
            "a.vr, line 3: boom\nThe program stopped.\n"
        );
    }
}
