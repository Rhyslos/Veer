# Veer

Veer is a new game-first programming language, designed from scratch by Rhyslos with Claude's help. It was called "Lust 3" while it had no name: Veer is meant to be a slightly matured Lust, with the same spirit, tidier.

It follows [Lust 2](https://github.com/Rhyslos/Lust), but starts over: only what's written in this repository's rulebook is part of the language. Lust 2 stays as it is and is used here only as a reference.

Veer programs are translated into [Luau](https://luau.org), the fast Lua made by Roblox, which runs them. The translator is written in Rust.

## What works today (version 0.4)

Version 0.4 brings modules: the things a game is made of, each with its fields, its methods and a state of its own. They build on the states from 0.3 and the basics from 0.2.

```
-- game.vr
state DoorState = [Locked, Shut, Open];

module Door {
    has {
        int strength: 3;
        state: DoorState.Locked;
    }

    method unlock() {
        state: DoorState.Shut;
    }
}

module Alarm {
    has { int rings: 0; }
    method ring() { rings +: 1; }
}

assembly House {
    has {
        Door front;
        Alarm alarm;
    }
}

module Game {
    has { int score: 0; }
    method addPoint() { score +: 1; }
}

House home: new House;          -- makes the house, its door and its alarm
home.front.unlock();
print(home.front.state);        -- Shut
Game.addPoint();
destroy home;                   -- its parts go too
end
```

**Modules (new in 0.4):**

- **`module Dog { has { … } method bark() { … } }`:** fields in `has`, set with `:`, then methods. Inside its methods, a module's fields and methods are named on their own: `hp -: 1;`, `bark();`.
- **Templates and one-of-a-kind modules:** a module made with `new` anywhere (`new Dog { name: "Bo" }`) is a template; one never made with `new` is one ready-made thing, used by its name (`Game.addPoint();`). Using a template by its name is a mistake, pointed out at every use.
- **`.` reads and sets fields and calls methods:** `pet.name`, `pet.hp +: 1;`, `pet.bark();`, with default and named values.
- **A module's own state:** `state: DoorState.Locked;` in its `has`. Anyone can read it (`front.state`); only its own methods change it, with `state: …;`.
- **`like`:** `module Wizard like Hero` has everything a Hero has; its methods of the same name replace the Hero's, and a Wizard fits anywhere a Hero is asked for. `is hero like Wizard?` asks what something really is.
- **Methods kept as values:** `method int(int n) triple: int n => n * 3;`, an existing method (`pick: doubleIt;`, `pet.bark`), and blocks made on the spot, `(int n) { return n * 3; }`, passed into methods as rules to follow.
- **Assemblies:** `assembly House { has { Door front; } }`. A module field with no value is a part, made with the assembly and owned by it; parts can have parts of their own.
- **`destroy goblin;`** removes a module and its parts. Every variable and field that held it holds `nothing` afterwards: `goblin == nothing` says yes, and `??` gives its fallback.

**States (from 0.3):** `state GameState = [MainMenu, ActiveGame [Exploration, Combat]];`, states as types, `check` and `when` covering every option, the one-line check (`mood is? Calm: "relaxed" | Angry: "furious"`), `==` for exactly an option and `in` for an option or any inside it, and loops through a state's options.

**The basics (from 0.2):**

- **Statements end with `;`,** `--` starts a comment, and **every file ends with `end`** on its last line.
- **Variables** with a type, a name and a value, set with `:`: `int`, `bigInt` (whole numbers of any size), `float`, `bool`, `string`, and states. A variable keeps its type, and `lock` keeps its value. Any variable can hold `nothing`.
- **Questions:** `is … ? then { }`, with more answers after `or is … ? then { }` and a last `or { }`.
- **Maths and comparing:** `+ - * / %` (`/` always gives a `float`), `== != < > <= >=`, `&&`, `||` and `not`, rounding with `.round()`, `.floor()` and `.ceil()`, and `+:` and `-:`.
- **Text:** joining with `+`, values in text (`"{name} has {hp} hp"`), `\{` and `\}` for plain braces, and the text tools: `count`, `upper`, `lower`, `contains`, `trim`, `int`, `float`, `decimals` and `padded`.
- **`??`** for a fallback when a value is `nothing`, **`either … ? … or …`** to pick one of two values, and **ranges** (`1..6`, `10..0 by -2`) in loops and after `in`.
- **Loops:** forever, a number of times, while a question says yes, counting, through a range, and through a state's options, with `stop` and `skip`.
- **Methods on their own:** typed values, the type they give back, `return`, default values (`int damage: 1`), and named values in calls (`spawn(x: 3, y: 5)`).
- **`print( … )`** shows any value; a `float` always shows its point (`3.0`), and `nothing` shows as `nothing`.
- **Mistakes are found before anything runs,** every one of them at once, each with its line, in plain words, and each says how to put it right. Then: "Nothing was run." **Problems while running** (maths with `nothing`, an `int` going past its limit, dividing by 0, a `check` on `nothing`) stop the program with the line, a plain message and a way forward: "lives is nothing, so 1 can't be taken from it", then how to ask about it first.

Arrays, vectors and the game maths (0.5), data blocks and `attach` (0.6), reacting over time with `update`, `enter`, `exit`, events, `link` and `async` (0.7), and saving, `try`, tests and sharing between files (0.8) come in the next versions, one milestone at a time. Using them now gives a plain message saying which version they come in.

## Using it

```
veer run hello.vr            runs a program
veer check hello.vr          looks for mistakes, without running
veer check --json hello.vr   the same, written as JSON for editors such as Ledger
veer --version               shows which version of Veer this is
```

`veer check --json` writes a list, one entry per mistake, with `file`, `line`, `column` (both counted from 1, the column in letters) and `message`. With no mistakes it writes `[]`.

`veer` ends with 0 when all went well, 1 when the program has mistakes or stopped with a problem, and 2 when the command itself couldn't be carried out (no such file, or a misspelt command).

## Building it

You need [Rust](https://rustup.rs) and a C++ compiler (Visual Studio's Build Tools on Windows; `g++` or `clang` on Linux), since Luau is built along with Veer.

```
cargo build --release        makes target/release/veer (veer.exe on Windows)
cargo test                   runs every test
```

The tests are described in [tests/README.md](tests/README.md), and how the code fits together in [src/README.md](src/README.md).

**For engines:** the translator is also a Rust library. Without its default `run` feature (`veer = { …, default-features = false }`) it needs nothing but Rust's own library: `veer::translate` turns a program into Luau, which the engine runs with its own Luau after `veer::luau::RUNTIME`.

## What's here

| File or folder | What it holds |
| --- | --- |
| [RULEBOOK.md](RULEBOOK.md) | The language as decided so far. The one source of truth. |
| [DECISIONS.md](DECISIONS.md) | Every decision in one list, each with its date and reason. |
| [OPEN.md](OPEN.md) | Questions still to decide, each with a recommendation, and choices made while building. |
| [CHANGELOG.md](CHANGELOG.md) | What each version added. |
| [src/](src/README.md) | The translator and the `veer` command. |
| [tests/](tests/README.md) | Test programs and the tests that run them. |
| [.github/](.github/README.md) | The checks GitHub runs on every change. |
| [CLAUDE.md](CLAUDE.md) | Working notes for Claude sessions. |
| [LICENSE](LICENSE) | The MIT licence. |

## Licence

Veer is open source under the [MIT licence](LICENSE): anyone may use, change, share and sell it, as long as the copyright notice comes along with Veer's own code.

**Games and programs made with Veer belong to whoever made them,** under any licence they like, paid or free, open or closed.
