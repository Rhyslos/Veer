# Veer

Veer is a new game-first programming language, designed from scratch by Rhyslos with Claude's help. It was called "Lust 3" while it had no name: Veer is meant to be a slightly matured Lust, with the same spirit, tidier.

It follows [Lust 2](https://github.com/Rhyslos/Lust), but starts over: only what's written in this repository's rulebook is part of the language. Lust 2 stays as it is and is used here only as a reference.

Veer programs are translated into [Luau](https://luau.org), the fast Lua made by Roblox, which runs them. The translator is written in Rust.

## What works today (version 0.3)

Version 0.3 brings states, Veer's central idea, on top of the basics from 0.2.

```
-- game.vr
state GameState = [
    MainMenu,
    ActiveGame [
        Exploration,
        Combat
    ]
];
state Mood = [Calm, Busy, Angry];

GameState now: GameState.ActiveGame.Combat;
Mood mood: Mood.Busy;

check now {
    when MainMenu { print("In the menu"); }
    when ActiveGame { print("Exploring"); }
    when ActiveGame.Combat { print("Fighting!"); }
}

string feeling: mood is? Calm: "relaxed" | Busy: "busy" | Angry: "furious";
print("Feeling {feeling}");

is now in GameState.ActiveGame? then {
    print("Playing");
}
loop (Mood m in Mood) {
    print(m);
}
end
```

**States (new in 0.3):**

- **`state Mood = [Calm, Busy, Angry];`** makes a state, and options can hold options of their own: `ActiveGame [Exploration, Combat]`. A state can be used anywhere in its file, even above the line it's written on.
- **A state is a type:** `GameState now: GameState.MainMenu;`, then `now: GameState.ActiveGame.Combat;`. Methods take and give back options too: `method Mood calmer(Mood m) { … }`.
- **`check` and `when`** go through a state's options. Every option must be covered, or the program doesn't run, and the message names what's missing. A `when` for an option covers the options inside it too, unless they have their own `when`: the most precise one wins.
- **The one-line check** gives a value for each option: `mood is? Calm: "relaxed" | Busy: "busy" | Angry: "furious"`.
- **`==` asks for exactly that option, and `in` for that option or any inside it:** during `ActiveGame.Combat`, `now == GameState.ActiveGame` says no and `now in GameState.ActiveGame` says yes.
- **`loop (Mood m in Mood)`** goes through every option, in the order written.
- **Printed, an option shows its path from the state:** `Calm`, `ActiveGame.Combat`.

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

Modules (with a module's own state), arrays, vectors, data blocks (and `attach`), `update`, `enter`, `exit` and the rest of the rulebook come in the next versions, one milestone at a time. Using them now gives a plain message saying they aren't ready yet in this version.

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
