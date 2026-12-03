//! The debugger: `veer run --debug`, which runs a program while an editor watches and steers
//! it over standard input and output, one JSON message to a line (docs/debug-json.md).
//!
//! The program is translated with a mark before each statement (`src/luau/notes.rs`). A mark
//! calls the debugger only when it must: on a line with a breakpoint, while stepping or when a
//! pause is wanted, and every few thousand statements so the editor is heard while code runs.
//! When the program pauses, the debugger waits right there, inside the mark, reading the
//! editor's messages: it reads the call stack and variables straight from Luau's stack, and
//! goes on when told. Between frames it listens too, so a program that's only waiting can be
//! paused, stopped or given breakpoints.
//!
//! Stepping, with each piece of code's call told apart by its `_veer`:
//!
//! - **into:** pauses on the next line run, anywhere.
//! - **over:** pauses on the next line of the same call, or once that call has ended, on the
//!   next line at its level or above in the same code (its caller, or the next `update`).
//! - **out:** pauses once the call has ended, on the next line at its level or above.
//!
//! Over and out keep to the coroutine (the waiting code) they started in, so stepping over an
//! `await` or a `wait` lets the game run on until that code goes on, and the editor is told
//! it's waiting. If that code ends, the next line run anywhere pauses.
//!
//! The same session runs `veer run --reload` too: the program is translated without the
//! debugger's marks, so it runs at full speed, and only `reload` and `stop` steer it. Both
//! take `reload` (see [`crate::reload`]): the new code is translated at once, and put in at
//! the next frame boundary, never in the middle of a frame.
//!
//! Only `veer` uses this today. An engine may want it later; it's kept apart from
//! [`crate::run::Game`] until then.

pub mod json;
mod stack;

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::io::Write;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::time::{Duration, Instant};

use mlua::{Compiler, Function, Lua, Table, Thread, Value};

use self::json::{Json, Object};
use crate::luau::notes::DebugNotes;
use crate::luau::{Editing, DEBUG_RUNTIME, RELOAD_RUNTIME, RUNTIME};
use crate::mistake::with_hints_as_json;
use crate::project::{as_written, Built, Translated};
use crate::run::{load, problem, shown_problem, store, stuck, Clock, Saves, Stop};

/// Translates the program again for a reload: given the editor's unsaved files (each file's
/// name as the editor gives it, and its text), and how to write it. `Err` when the program's
/// first file can't be read, in plain words.
pub type Rebuild = Box<dyn FnMut(&[(String, String)], &Editing) -> Result<Built, String>>;

/// What kind of session the editor started.
pub struct Session {
    /// `veer run --debug`: the debugger's marks are in, and every command works. Otherwise
    /// `veer run --reload`: only `start`, `reload` and `stop`.
    pub debugging: bool,
    /// How to translate the program again for `reload`; without it, `reload` isn't possible.
    pub rebuild: Option<Rebuild>,
}

/// The shape of the messages: it only goes up when something is taken away or changes meaning.
pub const FORMAT: u32 = 1;

/// The most items `expand` gives at once.
pub const MOST_ITEMS: usize = 1000;

/// How many items `expand` gives when it isn't told.
const ITEMS: usize = 100;

/// Real time aims for this many frames a second, as in `veer run`.
const FRAMES_A_SECOND: f64 = 60.0;

/// Runs a program translated for debugging ([`crate::project::translate_for_debugging`]),
/// reading the editor's messages, one to a line, from `commands`, and writing its own to `out`.
/// Gives back the exit code: 0 when the program ran to its end (or was stopped), 1 when it had
/// mistakes or problems.
pub fn debug(
    built: &Built,
    saves: &Saves,
    clock: Clock,
    commands: Receiver<String>,
    out: Box<dyn Write>,
) -> u8 {
    let session = Session {
        debugging: true,
        rebuild: None,
    };
    session_run(built, saves, clock, commands, out, session)
}

/// Runs a program translated for an editor's session ([`crate::project::translate_for_editor`]),
/// as `session` says: for the debugger, or only to reload its code while it runs. Otherwise as
/// [`debug`].
pub fn session_run(
    built: &Built,
    saves: &Saves,
    clock: Clock,
    commands: Receiver<String>,
    out: Box<dyn Write>,
    session: Session,
) -> u8 {
    let out = Rc::new(RefCell::new(out));
    let send = {
        let out = out.clone();
        move |line: String| {
            let mut out = out.borrow_mut();
            let _ = out.write_all(line.as_bytes());
            let _ = out.write_all(b"\n");
            let _ = out.flush();
        }
    };
    let ready = Object::new()
        .text("event", "ready")
        .number("format", FORMAT)
        .text("veer", crate::VERSION)
        .text("mode", if session.debugging { "debug" } else { "reload" })
        .raw(
            "files",
            &json::list(
                &built
                    .names
                    .iter()
                    .map(|n| json::text(n))
                    .collect::<Vec<_>>(),
            ),
        )
        .done();
    send(ready);
    let program = match &built.result {
        Ok(program) => program,
        Err(mistakes) => {
            let list = with_hints_as_json(&built.names, mistakes, &built.hints).replace('\n', "");
            send(
                Object::new()
                    .text("event", "mistakes")
                    .raw("mistakes", &list)
                    .done(),
            );
            send(ended(1, false));
            return 1;
        }
    };
    let notes = program.debug.clone();
    let Some(notes) = notes.or_else(|| (!session.debugging).then(DebugNotes::default)) else {
        send(
            Object::new()
                .text("event", "error")
                .text(
                    "message",
                    "This program wasn't translated for debugging, which is a bug in Veer.",
                )
                .done(),
        );
        send(ended(1, false));
        return 1;
    };
    let files = built.names.len();
    let mut lines = vec![BTreeSet::new(); files];
    for &(file, line) in &notes.lines {
        if let Some(set) = lines.get_mut(file) {
            set.insert(line);
        }
    }
    let debugger = Rc::new(RefCell::new(Debugger {
        commands,
        send: Box::new(send),
        names: built.names.clone(),
        real: built
            .names
            .iter()
            .map(|n| std::fs::canonicalize(n).ok())
            .collect(),
        notes,
        lines,
        breaks: vec![BTreeSet::new(); files],
        renamed: program.renamed.clone(),
        control: None,
        pause_wanted: false,
        stop_wanted: false,
        step: None,
        waiting_told: false,
        resumed: false,
        started: false,
        problems: 0,
        debugging: session.debugging,
        rebuild: session.rebuild,
        shape: program.shape.clone(),
        pending: None,
        asked: Vec::new(),
    }));
    // Before starting: breakpoints, and `start`.
    loop {
        let message = debugger.borrow().commands.recv();
        let Ok(message) = message else {
            return 0;
        };
        let flow = debugger.borrow_mut().handle(None, &message, None);
        match flow {
            Flow::Start => break,
            Flow::Quit => {
                debugger.borrow().tell(ended(0, true));
                return 0;
            }
            _ => {}
        }
    }
    run(&debugger, program, saves, clock)
}

fn ended(code: u8, stopped: bool) -> String {
    Object::new()
        .text("event", "ended")
        .number("code", code)
        .boolean("stopped", stopped)
        .done()
}

/// What a message from the editor leads to.
#[derive(PartialEq)]
enum Flow {
    /// Nothing changes: keep doing what was being done.
    Stay,
    /// `start`, before the program has started.
    Start,
    /// Go on from a pause (continue or a step).
    Go,
    /// Stop the program.
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum StepKind {
    Over,
    Into,
    Out,
}

/// A step under way: where it started, so the debugger knows when it's done.
struct Step {
    kind: StepKind,
    /// The coroutine it started in, unless it started outside any.
    thread: Option<Thread>,
    /// The call it started in (its `_veer`), and how deep that call is in its coroutine.
    call: u64,
    depth: i32,
    file: usize,
    line: usize,
}

/// A frame of the call stack: a piece of Veer code running, and the levels of Luau's stack
/// that are its own (code Veer wrote inside it, like a `try`'s block, has levels of its own).
struct Frame {
    levels: Vec<stack::Level>,
    piece: Option<usize>,
    file: usize,
    line: usize,
}

struct Debugger {
    commands: Receiver<String>,
    send: Box<dyn Fn(String)>,
    names: Vec<String>,
    /// Each file's full path, to match the editor's names for files.
    real: Vec<Option<PathBuf>>,
    notes: DebugNotes,
    /// Each file's lines with a mark: where a breakpoint can be.
    lines: Vec<BTreeSet<usize>>,
    breaks: Vec<BTreeSet<usize>>,
    renamed: Vec<(String, String)>,
    /// What the runtime gives the debugger to steer with (`V.debugger` in debug.luau).
    control: Option<Table>,
    pause_wanted: bool,
    stop_wanted: bool,
    step: Option<Step>,
    /// Whether the editor has been told the code being stepped is waiting.
    waiting_told: bool,
    /// Whether the program has just gone on from a pause, so real time starts again from now.
    resumed: bool,
    started: bool,
    /// How many problems were shown while the game carried on.
    problems: usize,
    /// Whether the debugger's marks are in (`--debug`), or only reloading is (`--reload`).
    debugging: bool,
    rebuild: Option<Rebuild>,
    /// The shape of the program running, which a reload compares with the new code's.
    shape: Option<crate::reload::Shape>,
    /// New code translated, waiting for the next frame boundary to go in.
    pending: Option<Pending>,
    /// The breakpoints the editor asked for, by file as it named it, so they're placed again
    /// on the new code's lines after a reload.
    asked: Vec<(String, Vec<usize>)>,
}

/// New code waiting to go in.
struct Pending {
    names: Vec<String>,
    program: Translated,
    id: Option<Json>,
}

impl Debugger {
    fn tell(&self, message: String) {
        (self.send)(message);
    }

    /// Tells the editor something went wrong with its message.
    fn complain(&self, id: Option<&Json>, message: &str) {
        let mut o = Object::new().text("event", "error");
        if let Some(id) = id {
            o = o.raw("id", &write_json(id));
        }
        self.tell(o.text("message", message).done());
    }

    /// The number of the file the editor means: its name as Veer shows it, or the same file
    /// by another path.
    fn file_named(&self, name: &str) -> Option<usize> {
        if let Some(i) = self.names.iter().position(|n| n == name) {
            return Some(i);
        }
        if let Ok(real) = std::fs::canonicalize(name) {
            if let Some(i) = self.real.iter().position(|r| r.as_ref() == Some(&real)) {
                return Some(i);
            }
        }
        let plain = |s: &str| s.replace('\\', "/");
        let wanted = plain(name);
        self.names.iter().position(|n| {
            plain(n).ends_with(&format!("/{wanted}")) || wanted.ends_with(&format!("/{}", plain(n)))
        })
    }

    /// Whether every mark should call the debugger, told to the runtime.
    fn set_on(&self) {
        if let Some(control) = &self.control {
            if let Ok(on) = control.get::<Function>("on") {
                let _ = on.call::<()>(self.step.is_some() || self.pause_wanted || self.stop_wanted);
            }
        }
    }

    /// Hears every message the editor has sent, without waiting.
    fn listen(&mut self, lua: Option<&Lua>) -> Flow {
        loop {
            match self.commands.try_recv() {
                Ok(message) => {
                    if self.handle(lua, &message, None) == Flow::Quit {
                        self.stop_wanted = true;
                        return Flow::Quit;
                    }
                }
                Err(TryRecvError::Empty) => return Flow::Stay,
                Err(TryRecvError::Disconnected) => {
                    // The editor has gone: nobody can steer the program now.
                    self.stop_wanted = true;
                    return Flow::Quit;
                }
            }
        }
    }

    /// Does what one message from the editor asks. `frames` is the call stack while paused.
    fn handle(&mut self, lua: Option<&Lua>, message: &str, frames: Option<&[Frame]>) -> Flow {
        let command = match json::parse(message) {
            Ok(command) => command,
            Err(why) => {
                self.complain(
                    None,
                    &format!(
                        "Veer couldn't read that message as JSON ({why}). Send one JSON object to \
                         a line, like {{\"command\": \"continue\"}}."
                    ),
                );
                return Flow::Stay;
            }
        };
        let id = command.get("id");
        let Some(name) = command.get("command").and_then(Json::text) else {
            self.complain(
                id,
                "Each message needs a \"command\", like {\"command\": \"continue\"}.",
            );
            return Flow::Stay;
        };
        let paused = frames.is_some();
        let debugging_only = [
            "setBreakpoints",
            "pause",
            "continue",
            "stepOver",
            "stepInto",
            "stepOut",
            "values",
            "expand",
        ];
        if !self.debugging && debugging_only.contains(&name) {
            self.complain(
                id,
                &format!(
                    "\"{name}\" works only with the debugger: start Veer with `veer run --debug` \
                     instead of `--reload`. Reloading works with both."
                ),
            );
            return Flow::Stay;
        }
        match name {
            "start" if !self.started => {
                self.started = true;
                Flow::Start
            }
            "start" => {
                self.complain(id, "The program has started already.");
                Flow::Stay
            }
            "setBreakpoints" => {
                self.set_breakpoints(&command, id);
                Flow::Stay
            }
            "stop" => Flow::Quit,
            "reload" => {
                self.reload(&command, id, paused);
                Flow::Stay
            }
            "pause" if paused => {
                self.complain(
                    id,
                    "The program is paused already. Send \"continue\" to go on.",
                );
                Flow::Stay
            }
            "pause" => {
                self.pause_wanted = true;
                self.set_on();
                Flow::Stay
            }
            "continue" | "stepOver" | "stepInto" | "stepOut" if !paused => {
                self.complain(
                    id,
                    &format!(
                        "\"{name}\" works only while the program is paused. Send \"pause\" first, \
                         or set a breakpoint."
                    ),
                );
                Flow::Stay
            }
            "continue" => {
                self.step = None;
                Flow::Go
            }
            "stepOver" | "stepInto" | "stepOut" => {
                let kind = match name {
                    "stepOver" => StepKind::Over,
                    "stepInto" => StepKind::Into,
                    _ => StepKind::Out,
                };
                let lua = lua.expect("a paused program has its Luau");
                self.step = Some(step_from(lua, kind, frames.unwrap_or_default()));
                self.waiting_told = false;
                Flow::Go
            }
            "values" | "expand" if !paused => {
                self.complain(
                    id,
                    &format!("\"{name}\" works only while the program is paused, when its values hold still."),
                );
                Flow::Stay
            }
            "values" => {
                let lua = lua.expect("a paused program has its Luau");
                self.values(lua, &command, id, frames.unwrap_or_default());
                Flow::Stay
            }
            "expand" => {
                self.expand(&command, id);
                Flow::Stay
            }
            other => {
                self.complain(
                    id,
                    &format!(
                        "Veer doesn't know the command \"{other}\". The commands are start, \
                         setBreakpoints, continue, pause, stepOver, stepInto, stepOut, values, \
                         expand, reload and stop."
                    ),
                );
                Flow::Stay
            }
        }
    }

    /// `setBreakpoints`: a file's breakpoints, all at once (an empty list clears them). Each
    /// goes on the line given, or the next line below it with code on, and the editor is told
    /// where each went.
    fn set_breakpoints(&mut self, command: &Json, id: Option<&Json>) {
        let Some(name) = command.get("file").and_then(Json::text) else {
            self.complain(
                id,
                "\"setBreakpoints\" needs the \"file\" and its \"lines\": {\"command\": \
                 \"setBreakpoints\", \"file\": \"hero.vr\", \"lines\": [12]}.",
            );
            return;
        };
        let wanted: Vec<usize> = match command.get("lines").map(|l| l.list()) {
            Some(Some(list)) => list.iter().filter_map(Json::count).collect(),
            None => Vec::new(),
            Some(None) => {
                self.complain(id, "\"lines\" is a list of line numbers, like [12, 30].");
                return;
            }
        };
        if let Some(i) = self.asked.iter().position(|(n, _)| n == name) {
            self.asked.remove(i);
        }
        self.asked.push((name.to_string(), wanted.clone()));
        self.place_breakpoints(name, &wanted, id);
    }

    /// Puts a file's breakpoints on the lines wanted, or the next line below each with code,
    /// and tells the editor where each went.
    fn place_breakpoints(&mut self, name: &str, wanted: &[usize], id: Option<&Json>) {
        let file = self.file_named(name);
        let mut placed = Vec::new();
        let mut set = BTreeSet::new();
        for &line in wanted {
            let at = file.and_then(|f| self.lines[f].range(line..).next().copied());
            if let Some(at) = at {
                set.insert(at);
            }
            placed.push(
                Object::new()
                    .number("line", line)
                    .raw("at", &at.map_or("null".to_string(), |a| a.to_string()))
                    .done(),
            );
        }
        if let Some(f) = file {
            if let Some(control) = &self.control {
                if let Ok(breaks) = control.get::<Function>("breaks") {
                    let lines: Vec<usize> = set.iter().copied().collect();
                    let _ = breaks.call::<()>((f, lines));
                }
            }
            self.breaks[f] = set;
        }
        let mut o = Object::new().text("event", "breakpoints");
        if let Some(id) = id {
            o = o.raw("id", &write_json(id));
        }
        self.tell(
            o.text("file", name)
                .maybe_text("veerFile", file.map(|f| self.names[f].as_str()))
                .raw("lines", &json::list(&placed))
                .done(),
        );
    }

    /// `reload`: the program is translated again, with the editor's unsaved files. With
    /// mistakes, the old code goes on running and the editor is told them; otherwise the new
    /// code waits for the next frame boundary (see [`apply_pending`]).
    fn reload(&mut self, command: &Json, id: Option<&Json>, paused: bool) {
        if !self.started {
            self.complain(
                id,
                "The program hasn't started yet, so there's nothing to reload: send \"start\", \
                 which reads the files as they are now.",
            );
            return;
        }
        let texts: Vec<(String, String)> = match command.get("files") {
            None | Some(Json::Null) => Vec::new(),
            Some(Json::Object(files)) => {
                let mut texts = Vec::new();
                for (name, text) in files {
                    let Some(text) = text.text() else {
                        self.complain(
                            id,
                            &format!(
                                "Each of \"files\" is a file's text, as a string: \"{name}\" \
                                 isn't one. Like {{\"files\": {{\"hero.vr\": \"…\"}}}}."
                            ),
                        );
                        return;
                    };
                    texts.push((name.clone(), text.to_string()));
                }
                texts
            }
            Some(_) => {
                self.complain(
                    id,
                    "\"files\" holds the files not saved yet, each name with its text: \
                     {\"files\": {\"hero.vr\": \"…\"}}. Leave it out to read every file \
                     from the disk.",
                );
                return;
            }
        };
        let editing = Editing {
            debug: self.debugging.then(|| self.notes.pieces.clone()),
            reload: true,
        };
        let Some(rebuild) = self.rebuild.as_mut() else {
            self.complain(id, "This session can't reload its code.");
            return;
        };
        let built = match rebuild(&texts, &editing) {
            Ok(built) => built,
            Err(why) => {
                self.complain(id, &why);
                return;
            }
        };
        let with_id = |o: Object| match id {
            Some(id) => o.raw("id", &write_json(id)),
            None => o,
        };
        match built.result {
            Err(mistakes) => {
                let list =
                    with_hints_as_json(&built.names, &mistakes, &built.hints).replace('\n', "");
                let (s, them) = if mistakes.len() == 1 {
                    ("", "it")
                } else {
                    ("s", "them")
                };
                self.tell(
                    with_id(Object::new().text("event", "reloadMistakes"))
                        .raw("mistakes", &list)
                        .text(
                            "message",
                            &format!(
                                "The new code has {} mistake{s}, so the game goes on with the \
                                 code it had. Put {them} right, then reload again.",
                                mistakes.len()
                            ),
                        )
                        .done(),
                );
            }
            Ok(program) => {
                if paused {
                    self.tell(
                        with_id(Object::new().text("event", "reloadWaiting"))
                            .text(
                                "message",
                                "The new code is ready. It goes in when the program goes on, \
                                 once the frame it's paused in has ended.",
                            )
                            .done(),
                    );
                }
                self.pending = Some(Pending {
                    names: built.names,
                    program,
                    id: id.cloned(),
                });
            }
        }
    }

    /// The new code is in: what the session knows of the program becomes the new code's, and
    /// the breakpoints are put on its lines again.
    fn take_new(&mut self, names: Vec<String>, program: &Translated) {
        self.real = names
            .iter()
            .map(|n| std::fs::canonicalize(n).ok())
            .collect();
        self.names = names;
        self.renamed = program.renamed.clone();
        self.shape = program.shape.clone();
        if let Some(notes) = &program.debug {
            self.notes = notes.clone();
        }
        let files = self.names.len();
        self.lines = vec![BTreeSet::new(); files];
        for &(file, line) in &self.notes.lines {
            if let Some(set) = self.lines.get_mut(file) {
                set.insert(line);
            }
        }
        if let Some(control) = &self.control {
            if let Ok(breaks) = control.get::<Function>("breaks") {
                for f in 0..files.max(self.breaks.len()) {
                    let _ = breaks.call::<()>((f, Vec::<usize>::new()));
                }
            }
        }
        self.breaks = vec![BTreeSet::new(); files];
        for (name, wanted) in self.asked.clone() {
            self.place_breakpoints(&name, &wanted, None);
        }
    }

    /// The name, kind and place of a frame, as JSON.
    fn frame_json(&self, i: usize, frame: &Frame) -> String {
        let piece = frame.piece.and_then(|p| self.notes.pieces.get(p));
        let (label, kind, module) = match piece {
            Some(p) => (
                as_written(&p.label, &self.renamed),
                p.kind,
                p.module.as_deref().map(|m| as_written(m, &self.renamed)),
            ),
            None => ("the program".to_string(), "block", None),
        };
        Object::new()
            .number("id", i)
            .text("name", &label)
            .text("kind", kind)
            .maybe_text("module", module.as_deref())
            .text("file", &self.names[frame.file.min(self.names.len() - 1)])
            .number("line", frame.line)
            .done()
    }

    /// A value as JSON for the editor: its name, type, text, and a number to ask for what's
    /// inside it.
    fn value_json(&self, name: &str, value: Value, float: bool, ty: Option<&str>) -> String {
        let described = self
            .control
            .as_ref()
            .and_then(|c| c.get::<Function>("describe").ok())
            .and_then(|f| {
                f.call::<(String, String, usize, Option<usize>)>((value, float, ty))
                    .ok()
            });
        let (text, word, reference, count) =
            described.unwrap_or_else(|| ("?".to_string(), "value".to_string(), 0, None));
        let mut o = Object::new()
            .text("name", name)
            .text("type", &as_written(&word, &self.renamed))
            .text("value", &as_written(&text, &self.renamed));
        if reference > 0 {
            o = o.number("ref", reference);
        }
        if let Some(count) = count {
            o = o.number("count", count);
        }
        o.done()
    }

    /// `values`: a frame's variables, the fields of `this`, and the names at the top of its
    /// file. Without a frame (paused between frames), the names at the top of every file.
    fn values(&self, lua: &Lua, command: &Json, id: Option<&Json>, frames: &[Frame]) {
        let index = match command.get("frame") {
            None | Some(Json::Null) => None,
            Some(n) => match n.count() {
                Some(i) if i < frames.len() => Some(i),
                _ => {
                    self.complain(
                        id,
                        &format!(
                            "There's no frame {} in the call stack: it has {} (counted from 0).",
                            write_json(n),
                            frames.len()
                        ),
                    );
                    return;
                }
            },
        };
        let mut scopes = Vec::new();
        let mut this = None;
        if let Some(i) = index {
            let frame = &frames[i];
            let head = frame
                .piece
                .and_then(|p| self.notes.pieces.get(p))
                .map_or(1, |p| p.head);
            // The piece's own level first, then the code Veer wrote inside it, so the
            // variables made innermost win.
            let mut found: Vec<(String, Value)> = Vec::new();
            for (n, level) in frame.levels.iter().rev().enumerate() {
                for (name, value) in stack::variables(lua, level.level, n == 0) {
                    if name == "self" {
                        this = Some(value);
                        continue;
                    }
                    let Some(name) = name.strip_prefix("v_") else {
                        continue;
                    };
                    match found.iter_mut().find(|(n, _)| n == name) {
                        Some(slot) => slot.1 = value,
                        None => found.push((name.to_string(), value)),
                    }
                }
            }
            let shown: Vec<String> = found
                .into_iter()
                .map(|(name, value)| {
                    let noted = self.notes.type_of(frame.file, head, frame.line, &name);
                    self.value_json(
                        &as_written(&name, &self.renamed),
                        value,
                        noted.is_some_and(|v| v.float),
                        noted.map(|v| v.ty.as_str()),
                    )
                })
                .collect();
            scopes.push(scope("variables", &shown));
            if let Some(Value::Table(me)) = &this {
                let fields = self.inside_of(me);
                scopes.push(scope("this", &fields));
            }
        }
        let top = self
            .control
            .as_ref()
            .and_then(|c| c.get::<Function>("top").ok())
            .and_then(|f| f.call::<Option<Table>>(()).ok())
            .flatten();
        if let Some(top) = top {
            let file = index.map(|i| frames[i].file);
            let shown: Vec<String> = self
                .notes
                .tops
                .iter()
                .filter(|t| file.is_none_or(|f| t.file == f))
                .map(|t| {
                    let key = format!("v_{}", t.inside);
                    let (name, value) = match &t.module {
                        Some(module) => (
                            format!("{}.{}", as_written(module, &self.renamed), t.inside),
                            self.control
                                .as_ref()
                                .and_then(|c| c.get::<Function>("static").ok())
                                .and_then(|f| f.call::<Value>((module.as_str(), key)).ok())
                                .unwrap_or(Value::Nil),
                        ),
                        None => (
                            as_written(&t.inside, &self.renamed),
                            top.get(key).unwrap_or(Value::Nil),
                        ),
                    };
                    self.value_json(&name, value, t.float, Some(&t.ty))
                })
                .collect();
            scopes.push(scope("top", &shown));
        }
        let mut o = Object::new().text("event", "values");
        if let Some(id) = id {
            o = o.raw("id", &write_json(id));
        }
        o = match index {
            Some(i) => o.number("frame", i),
            None => o.raw("frame", "null"),
        };
        self.tell(o.raw("scopes", &json::list(&scopes)).done());
    }

    /// A module's state and fields, each as JSON.
    fn inside_of(&self, module: &Table) -> Vec<String> {
        let Some(control) = &self.control else {
            return Vec::new();
        };
        let Ok(describe) = control.get::<Function>("describe") else {
            return Vec::new();
        };
        let Ok((_, _, reference, _)) = describe.call::<(String, String, usize, Option<usize>)>((
            module.clone(),
            false,
            None::<String>,
        )) else {
            return Vec::new();
        };
        if reference == 0 {
            return Vec::new();
        }
        self.entries(reference, 0, MOST_ITEMS).0
    }

    /// What's inside the value numbered `reference`, from item `from`, at most `count`, and
    /// how many there are in all.
    fn entries(&self, reference: usize, from: usize, count: usize) -> (Vec<String>, usize) {
        let Some(expand) = self
            .control
            .as_ref()
            .and_then(|c| c.get::<Function>("expand").ok())
        else {
            return (Vec::new(), 0);
        };
        let Ok((list, total)) = expand.call::<(Option<Table>, usize)>((reference, from, count))
        else {
            return (Vec::new(), 0);
        };
        let Some(list) = list else {
            return (Vec::new(), 0);
        };
        let mut out = Vec::new();
        for entry in list.sequence_values::<Table>().flatten() {
            let name: String = entry.get(1).unwrap_or_default();
            let text: String = entry.get(2).unwrap_or_default();
            let word: String = entry.get(3).unwrap_or_default();
            let reference: usize = entry.get(4).unwrap_or(0);
            let inside: Option<usize> = entry.get(5).unwrap_or(None);
            let mut o = Object::new()
                .text("name", &as_written(&name, &self.renamed))
                .text("type", &as_written(&word, &self.renamed))
                .text("value", &as_written(&text, &self.renamed));
            if reference > 0 {
                o = o.number("ref", reference);
            }
            if let Some(inside) = inside {
                o = o.number("count", inside);
            }
            out.push(o.done());
        }
        (out, total)
    }

    /// `expand`: what's inside a value, a page at a time.
    fn expand(&self, command: &Json, id: Option<&Json>) {
        let Some(reference) = command.get("ref").and_then(Json::count).filter(|r| *r > 0) else {
            self.complain(
                id,
                "\"expand\" needs the \"ref\" of a value, as \"values\" gave it: {\"command\": \
                 \"expand\", \"ref\": 3}.",
            );
            return;
        };
        let from = command.get("from").and_then(Json::count).unwrap_or(0);
        let count = command
            .get("count")
            .and_then(Json::count)
            .unwrap_or(ITEMS)
            .min(MOST_ITEMS);
        let (values, total) = self.entries(reference, from, count);
        if values.is_empty() && total == 0 {
            self.complain(
                id,
                &format!(
                    "There's no value {reference} to look inside. Values are numbered afresh each \
                     time the program pauses: ask for \"values\" again."
                ),
            );
            return;
        }
        let mut o = Object::new().text("event", "values");
        if let Some(id) = id {
            o = o.raw("id", &write_json(id));
        }
        self.tell(
            o.number("ref", reference)
                .number("from", from)
                .number("total", total)
                .raw("values", &json::list(&values))
                .done(),
        );
    }

    /// Whether a step under way has reached the line about to run.
    fn step_reached(&self, lua: &Lua, call: u64) -> bool {
        let Some(step) = &self.step else {
            return false;
        };
        if step.kind == StepKind::Into {
            return true;
        }
        let here = stack::coroutine(lua);
        let same = match (&step.thread, &here) {
            (Some(a), Some(b)) => a.to_pointer() == b.to_pointer(),
            (None, None) => true,
            _ => false,
        };
        if !same {
            // The code being stepped has ended: the next line run anywhere is next.
            return step.thread.as_ref().is_some_and(|t| {
                matches!(
                    t.status(),
                    mlua::ThreadStatus::Finished | mlua::ThreadStatus::Error
                )
            });
        }
        if step.kind == StepKind::Over && call == step.call {
            return true;
        }
        // Another call at the step's level or above: the call stepped in has ended.
        call != step.call && stack::depth_here(lua) <= step.depth
    }

    /// Pauses the program here, telling the editor why, and waits for it to say go on. Gives
    /// back whether to stop the program.
    fn pause(&mut self, lua: Option<&Lua>, reason: &str, message: Option<&str>) -> bool {
        self.pause_wanted = false;
        self.step = None;
        let frames = match lua {
            Some(lua) => frames_of(stack::levels(lua)),
            None => Vec::new(),
        };
        let listed: Vec<String> = frames
            .iter()
            .enumerate()
            .map(|(i, f)| self.frame_json(i, f))
            .collect();
        let mut o = Object::new().text("event", "paused").text("reason", reason);
        match frames.first() {
            Some(f) => {
                o = o
                    .text("file", &self.names[f.file.min(self.names.len() - 1)])
                    .number("line", f.line)
            }
            None => o = o.raw("file", "null").raw("line", "null"),
        }
        if let Some(message) = message {
            o = o.text("message", &as_written(message, &self.renamed));
        }
        self.tell(o.raw("frames", &json::list(&listed)).done());
        let quit = loop {
            let message = self.commands.recv();
            let Ok(message) = message else {
                break true;
            };
            match self.handle(lua, &message, Some(&frames)) {
                Flow::Go => break false,
                Flow::Quit => break true,
                _ => {}
            }
        };
        if let Some(control) = &self.control {
            if let Ok(forget) = control.get::<Function>("forget") {
                let _ = forget.call::<()>(());
            }
        }
        self.resumed = true;
        if quit {
            self.stop_wanted = true;
        } else {
            self.tell(Object::new().text("event", "continued").done());
        }
        self.set_on();
        quit
    }

    /// A mark called the debugger: line `line` of file `file` is about to run, in call `call`.
    /// Gives back whether to stop the program.
    fn hit(&mut self, lua: &Lua, file: usize, line: usize, call: u64) -> bool {
        if self.listen(Some(lua)) == Flow::Quit || self.stop_wanted {
            return true;
        }
        let reason = if self.pause_wanted {
            Some("pause")
        } else if self.breaks.get(file).is_some_and(|b| b.contains(&line)) {
            Some("breakpoint")
        } else if self.step_reached(lua, call) {
            Some("step")
        } else {
            None
        };
        match reason {
            Some(reason) => self.pause(Some(lua), reason, None),
            None => false,
        }
    }

    /// Between frames: tells the editor when the code being stepped is waiting, and pauses
    /// when a pause is wanted and no line ran to pause on. Gives back whether to stop.
    fn between_frames(&mut self, lua: &Lua) -> bool {
        if self.listen(None) == Flow::Quit || self.stop_wanted {
            return true;
        }
        if let Some(step) = &self.step {
            let waiting = step
                .thread
                .as_ref()
                .is_some_and(|t| t.status() == mlua::ThreadStatus::Resumable);
            if waiting && !self.waiting_told {
                let (file, line) = (step.file, step.line);
                self.waiting_told = true;
                self.tell(
                    Object::new()
                        .text("event", "waiting")
                        .text("file", &self.names[file.min(self.names.len() - 1)])
                        .number("line", line)
                        .done(),
                );
            }
        }
        if self.pause_wanted {
            return self.pause(Some(lua), "pause", None);
        }
        false
    }
}

/// A scope of values for `values`: `variables`, `this` or `top`.
fn scope(name: &str, values: &[String]) -> String {
    Object::new()
        .text("name", name)
        .raw("values", &json::list(values))
        .done()
}

/// The levels of the stack grouped into frames, each piece of Veer code with the levels of
/// code Veer wrote inside it, the one running now first.
fn frames_of(levels: Vec<stack::Level>) -> Vec<Frame> {
    let mut frames = Vec::new();
    let mut group: Vec<stack::Level> = Vec::new();
    for level in levels {
        let starts = level.veer.is_some();
        group.push(level);
        if starts {
            let top = &group[0];
            frames.push(Frame {
                file: top.file,
                line: top.line,
                piece: group.last().and_then(stack::Level::piece),
                levels: std::mem::take(&mut group),
            });
        }
    }
    // Levels below the last piece of Veer code are only Veer's way in (`V.begin`), unless
    // nothing else is there.
    if let Some(top) = group.first().filter(|_| frames.is_empty()) {
        frames.push(Frame {
            file: top.file,
            line: top.line,
            piece: None,
            levels: group,
        });
    }
    frames
}

/// A step starting from where the program is paused.
fn step_from(lua: &Lua, kind: StepKind, frames: &[Frame]) -> Step {
    let start = frames.first().and_then(|f| f.levels.last().map(|l| (f, l)));
    match start {
        Some((frame, level)) => Step {
            kind,
            thread: stack::coroutine(lua),
            call: level.veer.unwrap_or(0),
            depth: level.depth,
            file: frame.file,
            line: frame.line,
        },
        // Paused between frames: the next line run anywhere.
        None => Step {
            kind: StepKind::Into,
            thread: None,
            call: 0,
            depth: 0,
            file: 0,
            line: 0,
        },
    }
}

/// A JSON value written back as JSON (for an `id`, echoed as it came).
fn write_json(value: &Json) -> String {
    match value {
        Json::Null => "null".to_string(),
        Json::Bool(b) => b.to_string(),
        Json::Number(n) if n.fract() == 0.0 && n.abs() < 1e15 => format!("{}", *n as i64),
        Json::Number(n) => n.to_string(),
        Json::Text(t) => json::text(t),
        Json::List(items) => json::list(&items.iter().map(write_json).collect::<Vec<_>>()),
        Json::Object(fields) => format!(
            "{{{}}}",
            fields
                .iter()
                .map(|(k, v)| format!("{}: {}", json::text(k), write_json(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// Runs the program under the debugger, until it ends or is stopped.
fn run(debugger: &Rc<RefCell<Debugger>>, program: &Translated, saves: &Saves, clock: Clock) -> u8 {
    let lua = Lua::new();
    let debugging = debugger.borrow().debugging;
    if debugging {
        // Keep variables' names, which the debugger reads.
        lua.set_compiler(Compiler::new().set_debug_level(2));
    }
    let renamed = program.renamed.clone();
    let started = (|| -> mlua::Result<Table> {
        let d = debugger.clone();
        let write = lua.create_function(move |_, text: mlua::String| {
            let text = text.to_string_lossy();
            d.borrow().tell(
                Object::new()
                    .text("event", "output")
                    .text("text", &text)
                    .done(),
            );
            Ok(())
        })?;
        let d = debugger.clone();
        // Names as they are when the problem is shown: a reload may have changed them.
        let shown = lua.create_function(move |_, text: String| {
            let mut d = d.borrow_mut();
            let stop = shown_problem(&text, &d.renamed);
            d.problems += 1;
            d.tell(problem_json(&d.names, &stop, false));
            Ok(())
        })?;
        let (helpers, inside): (Table, Table) =
            lua.load(RUNTIME)
                .set_name("=runtime")
                .call((write, store(&lua, saves)?, shown))?;
        lua.load(RELOAD_RUNTIME)
            .set_name("=reloading")
            .call::<()>((&helpers, &inside))?;
        if !debugging {
            debugger
                .borrow()
                .tell(Object::new().text("event", "started").done());
            return Ok(helpers);
        }
        lua.load(DEBUG_RUNTIME)
            .set_name("=debugger")
            .call::<()>((&helpers, inside))?;
        let d = debugger.clone();
        let hit = lua.create_function(move |lua, (file, line, call): (usize, usize, f64)| {
            Ok(d.borrow_mut().hit(lua, file, line, call as u64))
        })?;
        let d = debugger.clone();
        let on_problem = lua.create_function(move |lua, message: String| {
            Ok(d.borrow_mut().pause(Some(lua), "problem", Some(&message)))
        })?;
        let start: Function = helpers.get("debugger")?;
        let control: Table = start.call((hit, on_problem))?;
        {
            let mut d = debugger.borrow_mut();
            for (file, lines) in d.breaks.iter().enumerate() {
                let lines: Vec<usize> = lines.iter().copied().collect();
                control
                    .get::<Function>("breaks")?
                    .call::<()>((file, lines))?;
            }
            d.control = Some(control);
            d.set_on();
            d.tell(Object::new().text("event", "started").done());
        }
        Ok(helpers)
    })();
    let finish = |stop: Option<Stop>| -> u8 {
        let d = debugger.borrow();
        let names = &d.names;
        let stopped = d.stop_wanted;
        let code = match &stop {
            Some(stop) => {
                d.tell(problem_json(names, stop, true));
                1
            }
            None if d.problems > 0 && !stopped => 1,
            None => 0,
        };
        d.tell(ended(code, stopped));
        code
    };
    let helpers = match started {
        Ok(helpers) => helpers,
        Err(e) => return finish(Some(problem(e, &renamed))),
    };
    if let Err(e) = load(&lua, &helpers, program) {
        return finish(Some(problem(e, &renamed)));
    }
    match frames(&lua, debugger, &helpers, clock) {
        Ok(Ok(())) => finish(None),
        Ok(Err(stop)) => finish(Some(stop)),
        Err(e) => {
            let renamed = debugger.borrow().renamed.clone();
            finish(Some(problem(e, &renamed)))
        }
    }
}

/// Puts in the new code waiting, if there is some: called between frames only. The debugger
/// isn't borrowed meanwhile, since the new code's starting values may reach a breakpoint.
fn apply_pending(lua: &Lua, debugger: &Rc<RefCell<Debugger>>, helpers: &Table) -> Result<(), Stop> {
    let Some(pending) = debugger.borrow_mut().pending.take() else {
        return Ok(());
    };
    let old = debugger.borrow().shape.clone().unwrap_or_default();
    let report = crate::reload::apply(lua, helpers, &old, &pending.program)?;
    let mut d = debugger.borrow_mut();
    d.take_new(pending.names, &pending.program);
    let entries = |list: &[crate::reload::Entry]| -> String {
        json::list(
            &list
                .iter()
                .map(|e| {
                    Object::new()
                        .text("name", &e.name)
                        .text("file", &e.place.file)
                        .number("line", e.place.line)
                        .text("message", &e.message)
                        .done()
                })
                .collect::<Vec<_>>(),
        )
    };
    let mut o = Object::new().text("event", "reloaded");
    if let Some(id) = &pending.id {
        o = o.raw("id", &write_json(id));
    }
    d.tell(
        o.text("message", &report.summary())
            .raw("changed", &entries(&report.changed))
            .raw("kept", &entries(&report.kept))
            .raw("reset", &entries(&report.reset))
            .raw("dropped", &entries(&report.dropped))
            .done(),
    );
    Ok(())
}

/// A problem as JSON for the editor. `stopped` says whether it stopped the whole program (with
/// `strict;`, say), rather than only the piece of code it happened in.
fn problem_json(names: &[String], stop: &Stop, stopped: bool) -> String {
    match stop {
        Stop::Problem {
            file,
            line,
            message,
        } => Object::new()
            .text("event", "problem")
            .text("file", &names[(*file).min(names.len() - 1)])
            .raw("line", &line.map_or("null".to_string(), |l| l.to_string()))
            .text("message", message)
            .boolean("stopped", stopped)
            .done(),
        Stop::Mistakes(mistakes) => {
            let list = with_hints_as_json(names, mistakes, &[]).replace('\n', "");
            Object::new()
                .text("event", "mistakes")
                .raw("mistakes", &list)
                .done()
        }
    }
}

/// The frame loop, as `veer run` has it, listening to the editor between frames.
fn frames(
    lua: &Lua,
    debugger: &Rc<RefCell<Debugger>>,
    helpers: &Table,
    clock: Clock,
) -> mlua::Result<Result<(), Stop>> {
    let frame: Function = helpers.get("frame")?;
    let status: Function = helpers.get("status")?;
    let gap = Duration::from_secs_f64(1.0 / FRAMES_A_SECOND);
    let mut last = Instant::now();
    let mut count = 0u64;
    loop {
        if debugger.borrow_mut().between_frames(lua) {
            return Ok(Ok(()));
        }
        // New code goes in here, between two frames.
        if let Err(stop) = apply_pending(lua, debugger, helpers) {
            return Ok(Err(stop));
        }
        let (state, message): (String, Option<String>) = status.call(())?;
        match state.as_str() {
            "done" | "quit" => return Ok(Ok(())),
            "stuck" => {
                let renamed = debugger.borrow().renamed.clone();
                return Ok(Err(stuck(&message.unwrap_or_default(), &renamed)));
            }
            _ => {}
        }
        if clock.frames.is_some_and(|most| count >= most) {
            return Ok(Ok(()));
        }
        if std::mem::take(&mut debugger.borrow_mut().resumed) {
            last = Instant::now();
        }
        let delta = match clock.step {
            Some(step) => step,
            None => {
                // Wait for the next frame, hearing the editor meanwhile.
                let next = last + gap;
                loop {
                    let now = Instant::now();
                    if now >= next {
                        break;
                    }
                    let message = debugger.borrow().commands.recv_timeout(next - now);
                    match message {
                        Ok(message) => {
                            let flow = debugger.borrow_mut().handle(Some(lua), &message, None);
                            if flow == Flow::Quit {
                                debugger.borrow_mut().stop_wanted = true;
                                return Ok(Ok(()));
                            }
                        }
                        Err(RecvTimeoutError::Timeout) => break,
                        Err(RecvTimeoutError::Disconnected) => {
                            debugger.borrow_mut().stop_wanted = true;
                            return Ok(Ok(()));
                        }
                    }
                }
                if std::mem::take(&mut debugger.borrow_mut().resumed) {
                    last = Instant::now() - gap;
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
