# Tools for hosts: running, reloading, debugging and reading fields from Rust

A **host** is a program that runs Veer inside itself, such as a game engine (the rulebook's section 18). Since 0.19, a host written in Rust can do everything `veer run` and an editor can, from its own code and on its own frame loop:

- **run** a program in its own Luau, calling a frame whenever it draws one;
- **put new code in while the game runs**, keeping every value, at a frame boundary it picks;
- **debug** it: breakpoints, pausing, stepping, and reading the call stack and values, without any JSON;
- **read and write a module's fields by name**, with Veer's types, for a Properties panel and for saving a game and loading it back.

Everything here is in the `veer` crate with its default `run` feature: `veer::host`, `veer::debug` and `veer::project`. `veer run --debug` and `veer run --reload` are a thin layer of JSON over the same calls ([debug-json.md](debug-json.md), [reload-json.md](reload-json.md)), so the two always behave the same.

## Use `veer::mlua`, never a mlua of your own

A host hands Veer its Luau and gets Veer's values back as Luau's own: `Lua`, `Table`, `Function`, `Value`. These come from the `mlua` crate, which carries a copy of Luau inside it, and a program can hold only one copy of Luau, so the host must use exactly the `mlua` Veer uses. Veer gives it as **`veer::mlua`** (since 0.20.1, which moved Veer to mlua 0.12): write `veer::mlua::Lua`, `use veer::mlua::{Function, Lua, Table};` and so on, and leave `mlua` out of the host's Cargo.toml.

```toml
[dependencies]
veer = { git = "https://github.com/Rhyslos/veer" }                     # right: Luau comes with it
# mlua = { version = "0.12", features = ["luau", "vendored"] }       # wrong: a second Luau, which can't be built in
```

Luau's C++ is built by mlua's `luau0-src` crate, which since mlua 0.12 leaves Luau's self-checks (its asserts) on in release builds, about 1.4 to 1.5 times as slow. Veer turns them off in its own `.cargo/config.toml`, but Cargo reads only the top program's, so a host puts the same in its own `.cargo/config.toml`:

```toml
[env]
LUAU_CXXFLAGS = "-DNDEBUG"
```

When Veer moves to a newer `mlua`, the host moves with it by taking the newer Veer, and Veer's changelog says what changed for hosts.

## Running a program: `Hosted`

```rust
use veer::host::{Hosted, Options, Status};
use veer::luau::Editing;
use veer::project::{translate_hosted_for_editor, Host};

let host = Host { library: "game".into(), fields: vec![("entity".into(), "Entity".into())] };
// For a session that can be reloaded; `debug: Some(Vec::new())` debugs it too.
let editing = Editing { debug: None, reload: false };
let built = translate_hosted_for_editor("main.vr", "main", &text, &mut files, &host, &editing);
let program = built.result.as_ref().expect("no mistakes");   // or show them

let options = Options { print: Box::new(|text| print!("{text}")), ..Options::default() };
let mut game = Hosted::new(veer::mlua::Lua::new(), program, &built.names, options)?;
// Set up the host's side here, with game.helpers() (`V`): V.hosted, its things…
game.start()?;                                    // runs the top of the file
loop {
    if !game.is_paused() {
        game.frame(delta)?;                       // update blocks, timers, waiting code, tweens
    }
    // draw, read input…
    if game.status()? != Status::Busy { break; }
}
```

- **`Hosted::new(lua, program, names, options)`** loads Veer's runtime into the host's own Luau (it takes the `Lua`), with reloading's side when the program was translated for an editor's session and the debugger's when for debugging. Nothing of the program runs yet, so the host can set up `V.hosted` and its own Luau first, through **`helpers()`**.
- **`Options`** says where what's printed goes (`print`), where problems go (`problem`; without it they're kept for `take_problems()`), where `Save` keeps saves (`saves`), the host's own random numbers (`chance`, anything with `float()` and `seed(n)`, so a game plays the same every run), and the debugger's [`Steer`](#debugging-from-rust).
- **`start()`** runs the top of the file. **`frame(delta)`** runs one frame; it does nothing while the program is paused or stopped. **`status()`** says `Busy`, `Done` or `Quit` (waiting code stuck for good is a problem). **`quit()`** stops the program as `quit;` does.
- **`attach(module, fields)`** puts a module on one of the host's things, as `V.attach` does, and gives it back as a [`Module`](#reading-and-writing-fields).
- **`attach_with(module, fields, values)`** (since 0.20.2) does the same with starting values for the module's own fields, given from Rust as [`Value`s](#reading-and-writing-fields), before its `init` runs, as the host's `fields` are:

```rust
let goblin = game.attach_with("Goblin", host_fields, &[
    ("hp", Value::Int(4)),
    ("mood", Value::Option { state: "Mood".into(), option: "Combat.Melee".into() }),
    ("target", Value::Module(crate_.clone())),
])?;
```

Each value is checked exactly as [`Fields::set`](#reading-and-writing-fields) checks it, in the same words, and every one is checked before anything is made: a field the module doesn't have, a value of the wrong type, a static field, a part, a field given twice, or a module that can't be put on a thing (a single module, one that isn't there) is a `Stop::Problem` naming it, and no module is made and no `init` runs. Fields not given start as written. `Value::Nothing` gives a field `nothing`. A module's own state isn't a field: put it in another option afterwards with `set_state` or `load_state`.

Translating: `translate_hosted` (a plain run), `translate_hosted_for_editor` (a run that can be reloaded, and debugged when `editing.debug` is set) and `translate_hosted_for_debugging` (the same, debugging). Each takes the host's `Host`, as `translate_hosted` always has.

## Stable Luau helpers

A host's own versions of its library's methods (`V.hosted`) give Veer's values back from Luau: Veer Game Engine's `position()` gives a `Vector2`, its `lineTrace` a `Vector3`. These helpers, on `V` (`game.helpers()`), make them. **What's documented here keeps working between versions, or the changelog says what changed for hosts;** `tests/host_helpers.rs` pins each one. The runtime's other names (`V.v2`, `V.rot`, `V.hex`, `V.states`, …) are the translator's own and may change; those used before 0.20.2 still work.

| Helper | Gives |
| --- | --- |
| `V.vector2(x, y)` | a `Vector2` |
| `V.vector3(x, y, z)` | a `Vector3` |
| `V.rotation(x, y, z)` | a `Rotation`: its turns about x, y and z, in degrees, as written in Veer |
| `V.colour(r, g, b, a)` | a `Colour`, each number from 0 to 1; leave out `a` (how see-through) for 1, solid |
| `V.web_colour(code)` | a `Colour` from its web code: `"#87ceeb"`, or `"#87ceeb80"` with how see-through |
| `V.option(state, path)` | one of a state's options, by the state's name and the option's path, as written: `V.option("Mood", "Awake.Wary")`. The same option every time, so `==` works on it. It works once the program has started (`start()`), since its states are made as the top of its files runs |
| `V.attach(module, fields)` | a new module put on one of the host's things (see [Running a program](#running-a-program-hosted)); `module` is its name or a kind given to the host's method |
| `V.like(m, kind)` | whether module `m` is a `kind`, or built on one |
| `V.list(modules, kind.__shown)` | an array of modules of a kind, for a method that gives back `Array(K)` |
| `V.attach_with(module, fields, values)` | (since 0.20.3) `V.attach` with starting values for the module's own fields, by name, as Veer's values: `V.attach_with("Hit", { entity = e }, { point = V.vector2(1, 2), distance = 2.5 })`. Each is checked as `V.field_set` checks it, every one before anything is made; fields not given start as written. For a call that gives back a module of the host's library, or puts one on a thing |
| `V.each(array)` | (promised since 0.20.3) each key and item of an array given to the host's call, in order, as they were when it started: `for key, item in V.each(list) do … end`. Keys are as Veer has them: positions counted from 0, or the array's own keys. `nothing` items come as `nil` |
| `V.send_from(thing, event, …)` | (since 0.20.3) the thing sends its event, as if its own code had: see [Sending a thing's event](#sending-a-things-event) |
| `V.stop(message)` | (promised since 0.20.3) stops the code that called the host, with a plain message shown like Veer's own problems, with the caller's file and line: `main.vr, line 12: entity.tileAt( … ) was given nothing: …`. As with Veer's own problems, that piece of code stops and the game goes on (the whole program stops under `strict;`). Write it as Veer's messages are: what's wrong, and how to put it right |

`V.modules` and the runtime's other names aren't promised: find a module by its name (`V.attach("Hit", …)`), or check one against a kind with `V.like`.

The rest of Veer's values are Luau's own: a number for an `int` or a `float`, a string for text, `true` and `false`, and `nil` for `nothing`. Each helper given something wrong stops with a plain message saying what it takes, with an example: "`V.vector2` takes 2 numbers (x, y), and y was nothing. Give it ordinary numbers, like `V.vector2(1, 2)`."; "`Mood` has no option `Sleepy`. Its options are `Calm`, `Awake.Alert` and `Awake.Wary`, …"; "`Mood.Awake` holds options of its own, and a value is always one of them: give `Awake.Alert` or `Awake.Wary`."

```lua
local V = ...
V.hosted = {
    Entity = {
        position = function(self) local x, y = engine.position(self); return V.vector2(x, y) end,
        lineTrace = function(self, to) local hit = engine.trace(self, to.x, to.y, to.z); return V.vector3(hit.x, hit.y, hit.z) end,
        mood = function(self) return V.option("Mood", engine.mood_path(self)) end,
    },
}
```

Veer checks the game's own code before running, but trusts what the host's methods give back: a method written to give a `Vector2` must give one.

## Sending a thing's event

A host often knows first that something happened to one of its things: an entity landed, a clip's frame came. Since 0.20.3 it sends the thing's own event, written in its library (`event Landed();`, `event Frame(FrameEvent which);` in `Entity`), as if the thing's code had sent it, and the game's code hears it through `link entity.Landed: landed;` as any event.

```rust
game.send(&entity, "Frame", &[Value::Option { state: "FrameEvent".into(), option: "Step".into() }])?;
game.send(goblin.table(), "Hurt", &[Value::Int(3)])?;
```

```lua
V.send_from(entity, "Landed")
V.send_from(entity, "Frame", V.option("FrameEvent", "Step"))
```

- **`Hosted::send(thing, event, values)`** from Rust, with each value a [`Value`](#reading-and-writing-fields), and **`V.send_from(thing, event, …)`** from Luau, with Veer's values.
- **The thing** is one of the program's modules ([`Module::table`](#reading-and-writing-fields)), or the host's own stand-in for a module of its library: a table whose metatable's `__shown` names the module, as Veer Game Engine's entities are. Its events are those written in its module, and in the modules it's built on.
- **When it's heard:** between frames, at once, before the call gives back, as an event sent at the top of a file is. From inside running code (a host's call made from `update`, say), as that code ends, as Veer's own `send` is: code after the call isn't interrupted.
- **Everything is checked first,** and nothing is sent when anything's wrong: a thing that isn't one, an event it doesn't have (with the ones it has: "`Entity` has no event called `Fram`. Its events are `Landed`, `Frame` and `Pushed`."), too many or too few values (with the event as written), and a value of the wrong type, in `Fields::set`'s words. From Rust that's a `Stop::Problem`; from Luau, a problem at the caller's line.
- A problem inside a linked method is Veer's own, as for any event: that method stops, and the game goes on.

## `veer info` for a program run inside a host

An editor inside a host (Veer Game Engine's) asks what every name is with **`veer::info::gather_hosted(shown, name, text, files, &host)`** (since 0.20.2), or `info_hosted` for the JSON, taking the host's `Host` as `translate_hosted` does. The host's library is read and checked with the program, even when nothing imports it, so a module using the host's fields (`entity.position`, `entity.get(Health)`) has no false mistakes, and the library's modules, methods and fields are in the info, among its `files`, with every use in the game's code pointing at them. The host's fields themselves (`entity`) have no definition, as they're written nowhere in a file; the host knows them. `gather` and `veer info` without a host are as before.

The `veer` command has no way in for this: `veer info` doesn't know a host's library or fields, and an editor inside the host calls the library instead.

## Putting new code in while the game runs

```rust
let built = translate_hosted_for_editor("main.vr", "main", &new_text, &mut files, &host,
                                        &game.reload_editing());
match game.reload(&built)? {
    Reload::In { report, breakpoints } => println!("{}", report.summary()),
    Reload::Mistakes { mistakes, message, .. } => println!("{message}"),   // nothing changed
}
```

- **The host picks the frame boundary:** call `reload` between two frames (never from inside one; it says so if it's tried). The new code runs from the next frame; every module keeps its fields and state, new fields and variables get their starting values, and the top of the file doesn't run again, exactly as with `veer run --reload`.
- **`reload_editing()`** says how to translate the new code: as new code for a running program, with the debugger's marks when this one has them.
- **What comes back is the same as the JSON's:** `Reload::In` holds the `Report` (`changed`, `kept`, `reset` and `dropped`, each thing's name, place and what happened, in plain words, and `summary()`), and, when debugging, where the breakpoints asked for went on the new code's lines. `Reload::Mistakes` holds the mistakes and hints, and the message `reloadMistakes` gives. `Err` only when the new code couldn't be loaded, which leaves the program partly changed.

## Debugging from Rust

Translate for debugging, give `Options` a `steer`, and drive the debugger with `game.debugger(|d| …)`:

```rust
use veer::debug::{Debugger, Go, Steer};

struct Panel { /* the host's debugger window */ }

impl Steer for Panel {
    // A pause in the middle of running code: at a breakpoint, after a step, asked for, or
    // before a problem stops a piece of code. The game stays paused until this answers.
    fn paused(&mut self, d: &mut Debugger<'_>) -> Go {
        let pause = d.pause_info().unwrap();          // why, and the call stack
        let values = d.values(Some(0)).unwrap();      // variables, this, top
        // … keep drawing the window here, until the user picks:
        Go::StepOver                                  // Continue, StepOver, StepInto, StepOut, Stop
    }
}

game.debugger(|d| d.set_breakpoints("main.vr", &[12, 30]));
```

**Two kinds of pause.** A pause **between frames** is only a state: `game.is_paused()` is true, `frame()` does nothing, and the host stops calling frames, keeps drawing, and reads values with `game.debugger(|d| d.values(None))`, which gives the names at the top of every file (there's no call stack between frames). It goes on with `d.go(Go::Continue)` (or a step, which pauses on the next line run anywhere, in the next frame). A pause **in the middle of running code** can't hand a half-run frame back to the host, so Veer calls the steer's `paused`, and the program stays paused, inside the frame, until it answers how to go on. That's how debuggers in game engines usually work: the host draws its window and answers its user from inside `paused`.

- **`d.pause()`** pauses at once between frames, or on the next line while code runs (and before `start`, on the first line). **`d.pause_on_next_line()`** always waits for the next line run; if a frame runs none (the game is only waiting, say for a timer), it pauses once that frame ends. **`d.stop()`** stops the program.
- **`d.set_breakpoints(file, lines)`** sets a file's breakpoints all at once (an empty list clears them), each on the line given or the next one below it with code; it says where each went. They're kept, and put on the new code's lines after a reload.
- **`d.is_paused()`, `d.pause_info()`** say whether, why (`Reason`: breakpoint, step, pause or problem, with the problem's message) and where: the call stack, each frame's name as Veer shows it (`Goblin.hit`, `update Calm in Goblin`), its kind, module, file and line.
- **`d.values(frame)`** gives a frame's values in scopes (`variables`, `this`, `top`), each value's name, type, text and a `reference` to look inside it; **`d.expand(reference, from, count)`** gives what's inside, a page at a time. References last only while the program stays paused.
- The steer's **`running(d)`** is called every few thousand statements while code runs, so a host can pause or stop code that never ends; **`waiting(file, line)`** says the code being stepped over is waiting (`await`, `wait`), so the game runs on until it goes on.
- Code the host runs while paused (writing a field, `set_state`) never pauses again.

## Reading and writing fields

`game.fields()` gives a `Fields`, which reads and writes a module's fields by name. A host that loads the runtime itself makes one with `Fields::new(&lua, &helpers)`. A module is a `Module`, the Luau table `V.attach` gives back (`Module(table)`), always by reference.

```rust
let fields = game.fields();
for field in fields.list(&goblin)? {            // name, type, private, static, locked, part, value, hints
    println!("{}: {} = {:?}", field.name, field.ty, field.value);
}
fields.set(&goblin, "hp", &Value::Int(12))?;
fields.check(&goblin, "hp", &Value::Float(2.5))?;   // would it fit? changes nothing
fields.set_state(&goblin, &Value::Option { state: "Mood".into(), option: "Angry".into() })?;
fields.set_static("Goblin", "count", &Value::Int(0))?;
```

**Values** (`veer::host::Value`) are Veer's own, each with its type, so an `int` and a `float` are never mixed up:

| Veer | `Value` |
| --- | --- |
| `nothing` | `Nothing` (any field may hold it) |
| `int`, `bigInt`, `float` | `Int(i64)`, `BigInt(digits)`, `Float(f64)` |
| `bool`, `string` | `Bool`, `Text` |
| `Vector2`, `Vector3`, `Rotation`, `Colour` | `Vector2([x, y])`, `Vector3([x, y, z])`, `Rotation([x, y, z])` in degrees, `Colour([r, g, b, a])`, each from 0 to 1 |
| a state's option | `Option { state: "Mood", option: "Combat.Melee" }` |
| a data block | `Data { name, values }`, every value by name |
| an array | `Array(vec![(key, item), …])`, keys `Int` (0, 1, 2… for a list), `Text` or `Option` |
| a grid | `Grid { width, height, squares }`, row by row |
| a module | `Module(Module)`, by reference: the very one the game holds |
| a `Kind` (since 0.20) | `Kind("Health")`: the module's name, as written; checked, when written, to be a module that fits the field's `Kind(…)` |
| a method kept as a value, `Task`, `Timer`, `Cooldown` | `Other { kind, text }`: read only |

**Hints for a Properties panel** (since 0.20). A field written with hints (`float speed: 5 (0..10, "How fast it walks");` under `group "Movement";`) has them in `field.hints`, a `Hints`: `range`, two `Value`s of the field's type (`Float(0.0)` and `Float(10.0)` here; `Int`s for an `int`, `BigInt`s for a `bigInt`), `tip` and `group`, each `None` when it isn't written. Veer never keeps a value inside its range: a host showing a slider keeps it there itself, and `set` takes any value that fits the type. A Properties panel usually leaves out private fields (`field.private`). A host in Luau gets `range` (two numbers), `tip` and `group` in `V.field_list`.

**Writing checks first, and changes nothing when the value doesn't fit.** The `Refused` says why in plain words, and what to give instead:

- an `int` given a `float`: "`hp` is an `int`, a whole number, so it can't hold 2.5, a `float`. Give it a whole number, like 3." (An `int` fits where a `float` or a `bigInt` goes, as in Veer.)
- a field that isn't there: "`Goblin` has no field called `hpp`. Its fields are `hp`, `gold`, …"
- an option of another state, one that isn't there, or a group: "`mood` holds one of `Mood`'s options, so it can't hold `Weather.Rainy`. Give it one of `Mood`'s options: `Calm`, `Angry`, `Combat.Melee` or `Combat.Ranged`."
- a data block missing a value or with one too many, an array given a key twice, a grid given the wrong number of squares, a colour outside 0 to 1, a number Veer can't hold (`NaN`, infinity), a module of the wrong kind or one that was destroyed;
- an assembly's part ("can't be swapped for another. Change the part's own fields instead."), a `Cooldown`, `Timer`, `Task` or method ("only the program's own code can make"), a static field through a copy or a copy's field through the template, and a module that was destroyed.

**Choices made for hosts** (see OPEN.md, "Made in 0.19"):

- **Hosts may read and write `private` and `lock` fields.** A Properties panel shows them (the `Field` says which they are, so it can hide them), and loading a save must put them back.
- **A module's own state is changed on its own, two ways:** `set_state` puts it in another option as its own code would, so `exit` and `enter` run; `load_state` puts it there quietly, as loading a save does: no `exit` or `enter` runs, what the options it leaves had started stops, `stateTime` counts from now and `stateOrigin` stays as it was. Writing `state` as a field is refused, pointing to these.
- **Static fields** are reached by the module's name: `statics("Goblin")`, `get_static`, `set_static`. A module built with `like` shares its static values with the module they're written in.

### Saving and loading a module

```rust
let saved: Snapshot = fields.snapshot(&goblin)?;     // later…
fields.restore(&fresh_goblin, &saved)?;
```

A **`Snapshot`** is everything one module holds, as plain values: its module's name, its state's option, every field (private and locked ones too), and each of its parts as a snapshot of its own. Methods kept as values, tasks, timers and cooldowns aren't in it, as a save never holds them. Fields holding other modules hold them by reference, so a host saving to disk swaps each for its own name for that thing, and back when loading.

**`restore`** checks everything (every field, every part, the state) before changing anything, so a snapshot that doesn't fit, say a field taken out of the game since, changes nothing; the `Refused` names the first thing that didn't fit. Fields the snapshot doesn't name keep their values, and the state goes in quietly, as with `load_state`. A host loading saves from an older version of its game can take fields out of the snapshot first: it's plain data.

### A host in Luau

A host's own Luau gets the same calls on `V`, with Veer's own Luau values, made with the [stable helpers](#stable-luau-helpers) (an option `V.option("Mood", "Angry")`; a vector `V.vector3(1, 2, 3)`), checked the same way, each refused with a Luau error holding the same message:

| Call | Does |
| --- | --- |
| `V.field_list(m)` | the fields, each `{ name, type, private, static, lock, part, value }` |
| `V.field_get(m, name)`, `V.field_set(m, name, value)` | one field; `field_set` keeps a checked copy of an array or grid given |
| `V.state_get(m)`, `V.state_set(m, option)`, `V.state_load(m, option)` | the module's own state: `state_set` runs `exit` and `enter`, `state_load` doesn't |
| `V.static_list(name)`, `V.static_get(name, field)`, `V.static_set(name, field, value)` | static fields, by the module's name |

### Kinds in a host's library

Veer Game Engine's library reaches a thing's components with kinds (since 0.20, the rulebook's section 13):

```
export module Entity {
    method K get(Kind(Component) K) { return nothing; }
    method bool has(Kind(Component) K) { return false; }
    method Array(K) all(Kind(Component) K) { return []; }
}
```

A game writes `Health h: entity.get(Health);`, known to be a Health before running. The host's own versions, in `V.hosted`, receive the kind as the module's template (`C.Health`, a table whose `__shown` is its name as written): `V.like(m, kind)` asks whether a module is one, `V.attach(kind, fields)` makes one, and the host gives back a module of that kind or `nil` (`nothing`). For `all`, it gives an array made with `V.list({ … }, kind.__shown)`. Only modules of that kind may be given back: Veer checks the game's own code, but trusts the host's.

A number given for an `int` must be whole; one for a `float` may be any.

## The example host

`tests/host_attach.rs` puts modules on things with starting values of every kind and checks every refusal against `Fields::set`'s; `tests/host_helpers.rs` pins the stable Luau helpers. `tests/host_session.rs` is a small host, as a game engine would be: a library giving every module `entity`, its own Luau putting modules on things, a frame loop that stops calling frames while paused, new code put in between frames, a `Steer` stepping through an `update`, and a library whose `get`, `has` and `all` take kinds, filled in by the host. `tests/host_fields.rs` reads and writes every type, gives a field's hints, checks every refusal's message (`tests/host/refusals.txt`), saves a goblin and loads it into another, and writes thousands of random values, none of which may break anything.
