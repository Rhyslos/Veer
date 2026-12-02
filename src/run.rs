//! Running a program: translate it, then run the Luau with Luau itself (through mlua).
//!
//! A program runs its top of the file first, then frame after frame (the game's clock) while
//! anything is left to happen: an `update` that runs, a timer, a tween, or waiting code. A
//! [`Clock`] says how long each frame is, and how many there may be at most.

use std::io::Write;
use std::time::{Duration, Instant};

use mlua::{Function, Lua, Table};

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

/// How the game's clock runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clock {
    /// Each frame's `delta` in seconds, the same every frame, so a run can be repeated exactly
    /// (`veer run --step 0.016`); or `None` for real time, at about 60 frames a second.
    pub step: Option<f64>,
    /// The most frames to run; `None` runs until nothing is left to happen.
    pub frames: Option<u64>,
}

impl Clock {
    /// Real time, until nothing is left to happen: what `veer run` does on its own.
    pub fn real() -> Clock {
        Clock {
            step: None,
            frames: None,
        }
    }

    /// The same `delta` every frame, for repeatable runs and tests, with at most `frames`.
    pub fn fixed(step: f64, frames: Option<u64>) -> Clock {
        Clock {
            step: Some(step),
            frames,
        }
    }
}

/// Real time aims for this many frames a second.
const FRAMES_A_SECOND: f64 = 60.0;

/// Runs a program, sending what it prints to `out`.
pub fn run(source: &str, out: &mut dyn Write, clock: Clock) -> Result<(), Stop> {
    let luau = crate::translate(source).map_err(Stop::Mistakes)?;
    run_luau(&luau, out, clock)
}

/// Runs a program already translated to Luau.
pub fn run_luau(luau: &str, out: &mut dyn Write, clock: Clock) -> Result<(), Stop> {
    let lua = Lua::new();
    let result = lua.scope(|scope| {
        let write = scope.create_function_mut(|_, text: mlua::String| {
            out.write_all(&text.as_bytes())
                .map_err(mlua::Error::external)
        })?;
        let helpers: Table = lua.load(RUNTIME).set_name("=runtime").call(write)?;
        lua.load(luau).set_name("=program").call::<()>(&helpers)?;
        frames(&helpers, clock)
    });
    let flushed = out.flush();
    result.map_err(problem)??;
    flushed.map_err(|e| Stop::Problem {
        line: None,
        message: format!("What the program printed couldn't be shown: {e}."),
    })
}

/// Runs frame after frame until nothing is left to happen, or `clock.frames` have run. Gives
/// `Err` inside `Ok` when waiting code is stuck for good.
fn frames(helpers: &Table, clock: Clock) -> mlua::Result<Result<(), Stop>> {
    let frame: Function = helpers.get("frame")?;
    let status: Function = helpers.get("status")?;
    let gap = Duration::from_secs_f64(1.0 / FRAMES_A_SECOND);
    let mut last = Instant::now();
    let mut count = 0u64;
    loop {
        let (state, message): (String, Option<String>) = status.call(())?;
        match state.as_str() {
            "done" => return Ok(Ok(())),
            "stuck" => return Ok(Err(stuck(&message.unwrap_or_default()))),
            _ => {}
        }
        if clock.frames.is_some_and(|most| count >= most) {
            return Ok(Ok(()));
        }
        let delta = match clock.step {
            Some(step) => step,
            None => {
                let next = last + gap;
                let now = Instant::now();
                if next > now {
                    std::thread::sleep(next - now);
                }
                let now = Instant::now();
                let delta = now.duration_since(last).as_secs_f64();
                last = now;
                delta
            }
        };
        frame.call::<()>(delta)?;
        count += 1;
    }
}

/// The problem for waiting code stuck for good, with its line taken out of the message.
fn stuck(message: &str) -> Stop {
    let (line, message) = split_line(message);
    Stop::Problem {
        line,
        message: message.to_string(),
    }
}

/// A game an engine runs: its own Luau, with the program's top of the file already run.
/// The engine calls [`Game::frame`] once for each frame it draws.
pub struct Game {
    // Kept so the functions below stay alive.
    _lua: Lua,
    frame: Function,
    status: Function,
}

impl Game {
    /// Translates and starts a program: its top of the file runs until it ends or first
    /// waits. What it prints goes to `write`.
    pub fn start(source: &str, write: impl FnMut(&str) + 'static) -> Result<Game, Stop> {
        let luau = crate::translate(source).map_err(Stop::Mistakes)?;
        let lua = Lua::new();
        let mut write = write;
        let started = (|| {
            let show = lua.create_function_mut(move |_, text: mlua::String| {
                write(&text.to_str()?);
                Ok(())
            })?;
            let helpers: Table = lua.load(RUNTIME).set_name("=runtime").call(show)?;
            lua.load(&luau).set_name("=program").call::<()>(&helpers)?;
            Ok::<_, mlua::Error>((helpers.get("frame")?, helpers.get("status")?))
        })();
        let (frame, status) = started.map_err(problem)?;
        Ok(Game {
            _lua: lua,
            frame,
            status,
        })
    }

    /// One frame of the game, `delta` seconds after the last: `update` blocks, timers,
    /// waiting code and tweens move on.
    pub fn frame(&mut self, delta: f64) -> Result<(), Stop> {
        self.frame.call::<()>(delta).map_err(problem)
    }

    /// Whether anything is left to happen. Waiting code stuck for good is a problem.
    pub fn busy(&self) -> Result<bool, Stop> {
        let (state, message): (String, Option<String>) = self.status.call(()).map_err(problem)?;
        match state.as_str() {
            "done" => Ok(false),
            "stuck" => Err(stuck(&message.unwrap_or_default())),
            _ => Ok(true),
        }
    }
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
        run(source, &mut out, Clock::fixed(0.25, Some(100))).unwrap();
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

    /// Runs Luau with the runtime's helpers as `V`, giving back what it returns.
    fn with_runtime(code: &str) -> bool {
        let lua = Lua::new();
        let write = lua.create_function(|_, _: mlua::String| Ok(())).unwrap();
        let helpers: Table = lua.load(RUNTIME).call(write).unwrap();
        lua.globals().set("V", helpers).unwrap();
        lua.load(code).eval().unwrap()
    }

    #[test]
    fn arrays_stay_plain_lists_until_they_need_more() {
        // Adding, setting the next position and removing the last item keep a plain list.
        assert!(with_runtime(
            "local a = V.list({10, 20, 30}, 'int'); V.add(a, 40); V.set(a, 4, 50); \
             V.set(a, 0, 5); V.remove(a, 4); V.remove(a, 3); \
             return V.is_plain_list(a) and V.size(a) == 3 and V.get(a, 0) == 5"
        ));
        // Keys that are just the positions, written out, make a plain list too.
        assert!(with_runtime(
            "return V.is_plain_list(V.map({0, 'a', 1, 'b'}, 'string'))"
        ));
        assert!(with_runtime(
            "return not V.is_plain_list(V.map({1, 'a'}, 'string'))"
        ));
    }

    #[test]
    fn arrays_switch_in_place_for_everything_holding_them() {
        // Removing from the middle switches the same table, so another holder sees it.
        assert!(with_runtime(
            "local a = V.list({10, 20, 30}, 'int'); local held = a; V.remove(a, 1); \
             return held == a and not V.is_plain_list(held) and V.size(held) == 2 \
             and V.get(held, 2) == 30 and V.get(held, 1) == nil"
        ));
        // So does a chosen key.
        assert!(with_runtime(
            "local a = V.list({1}, 'int'); local held = a; V.set(a, 'x', 2); \
             return not V.is_plain_list(held) and V.get(held, 'x') == 2 and V.get(held, 0) == 1"
        ));
        // Clearing makes it a plain list again.
        assert!(with_runtime(
            "local a = V.list({1}, 'int'); V.set(a, 'x', 2); V.clear(a); V.add(a, 3); \
             return V.is_plain_list(a) and V.get(a, 0) == 3"
        ));
    }

    #[test]
    fn an_engine_moves_the_frames_itself() {
        use std::cell::RefCell;
        use std::rc::Rc;
        let printed = Rc::new(RefCell::new(String::new()));
        let into = printed.clone();
        let source = "module Spinner {\n    has { int n: 0; }\n    update { n +: 1; print(n); }\n}\n\
                      Spinner s: new Spinner;\nprint(\"made\");\nafter 0.5 { print(\"half\"); }\nend";
        let mut game = Game::start(source, move |text| into.borrow_mut().push_str(text)).unwrap();
        assert_eq!(*printed.borrow(), "made\n");
        assert!(game.busy().unwrap());
        for _ in 0..3 {
            game.frame(0.25).unwrap();
        }
        assert_eq!(*printed.borrow(), "made\n1\n2\nhalf\n3\n");
    }

    #[test]
    fn an_engine_hears_of_problems_and_stuck_waits() {
        let mut game = Game::start(
            "async method f() { wait 1; int x: nothing; print(x + 1); }\nf();\nend",
            |_| {},
        )
        .unwrap();
        let stop = game.frame(1.0).unwrap_err();
        assert!(
            matches!(stop, Stop::Problem { line: Some(1), .. }),
            "{stop:?}"
        );
        let game = Game::start("bool b: false;\nwait { is b? }\nend", |_| {}).unwrap();
        let stop = game.busy().unwrap_err();
        assert!(
            matches!(stop, Stop::Problem { line: Some(2), .. }),
            "{stop:?}"
        );
        let game = Game::start("print(1);\nend", |_| {}).unwrap();
        assert!(!game.busy().unwrap());
    }

    #[test]
    fn real_time_waits_for_real() {
        let start = std::time::Instant::now();
        let mut out = Vec::new();
        run("after 0.05 { print(1); }\nend", &mut out, Clock::real()).unwrap();
        assert_eq!(out, b"1\n");
        assert!(start.elapsed().as_secs_f64() >= 0.05);
    }

    #[test]
    fn a_problem_while_running_names_the_veer_line() {
        let mut out = Vec::new();
        let stop = run_luau(
            "local V = ...;\n\nerror(\"boom\")\n",
            &mut out,
            Clock::fixed(0.25, Some(1)),
        )
        .unwrap_err();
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
