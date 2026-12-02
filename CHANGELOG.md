# Changelog

What each version of Veer added, newest first.

## 0.3.0: States

States, from the rulebook's sections 7 and 8, and everything about them that doesn't need modules.

- **States:** `state GameState = [MainMenu, ActiveGame [Exploration, Combat]];`, with options inside options. A state can be used anywhere in its file, even above its line.
- **States as types:** variables (`GameState now: GameState.MainMenu;`), methods' values, their defaults and what they give back. Any of them can hold `nothing`.
- **`check` and `when`,** covering every option: one left out stops the program from running, with a message naming it and the `when` to add. The most precise `when` wins, whatever order they're written in.
- **The one-line check:** `mood is? Calm: "relaxed" | Busy: "busy" | Angry: "furious"`, covering every option too.
- **`==` and `in`:** `==` is exactly that option; `in` is that option or any inside it.
- **Loops through a state's options:** `loop (Mood m in Mood) { … }`, in the order written.
- **Options as text:** `print(now)` and `"{now}"` show the option's path from its state, like `ActiveGame.Combat`.
- **Every mistake now says how to put it right** (decision 117), including the older ones and the problems that stop a running program.
- **Plain messages** for what comes later: a module's own state (`state: …`), `attach` and values on options, `update`, `enter` and `exit`.
- **Tests:** test programs for each part, programs that stop on purpose (a `check` on `nothing`), and a random test that makes states with options inside options and checks every option goes to the most precise `when`.

## 0.2.0: The basics

The basics of the language, from the rulebook's sections 2 to 6, 9, 11, 12 and part of 13.

- **Variables:** `int`, `bigInt`, `float`, `bool` and `string`, set with `:`. A variable keeps its type; `lock` keeps its value. Any variable can hold `nothing`, and `print` and text show it as `nothing`.
- **Questions:** `is … ? then { }`, `or is … ? then { }` and a last `or { }`.
- **Maths:** `+ - * / %`, with `/` always giving a `float`; `.round()`, `.floor()` and `.ceil()`; `+:` and `-:`. An `int` going past 9,007,199,254,740,991 stops the program with a plain message; a `bigInt` holds whole numbers of any size.
- **Comparing and joining questions:** `== != < > <= >=`, `&&`, `||` and `not`.
- **Text:** joining with `+` (the other side turns into text), values in text (`"{name} has {hp} hp"`), `\{` and `\}` for plain braces, and the text tools `count`, `upper`, `lower`, `contains`, `trim`, `int`, `float`, `decimals` and `padded`.
- **`??`, `either`, and ranges** (`1..6`, `10..0 by -2`, `is hp in 1..5?`).
- **Loops:** `loop { }`, `loop 3 { }`, `loop (hp > 0) { }`, counting, and ranges, with `stop` and `skip`.
- **Methods on their own,** with typed values, the type they give back, `return`, default values and named values. A method can be called above where it's written.
- **Using `nothing`** in maths or comparisons stops the program, naming the variable and the line: `lives is nothing, so 1 can't be taken from it.`
- **Plain messages** for everything not built yet ("`state` isn't ready yet in this version of Veer."), and for words from other languages (`if`, `while`, `null`).
- **Tests:** a test program for each part, programs that stop on purpose while running, and a new random test that builds values from every type and sign.

## 0.1.0: Groundwork

The first version: the `veer` command and the smallest part of the language.

- **The `veer` command:** `veer run <file.vr>` runs a program, `veer check <file.vr>` looks for mistakes without running (`--json` writes them for editors such as Ledger: file, line, column and message), and `veer --version`.
- **Programs run on Luau,** built into `veer` itself, so there's nothing else to install.
- **The language so far:** statements ending with `;`, `--` comments, `end` on a file's last line, and `print( … )` of text and numbers. A `float` always shows its point (`3.0`), with up to 15 digits.
- **Mistakes in plain words,** every one found before running, each with its line; then "Nothing was run."
- **The translator is a Rust library too,** so an engine can use it.
- **Tests:** `cargo test` runs every program in `tests/run` and `tests/mistakes` against what it should give, plus a test that random and broken programs never crash the translator.
- **Checks on GitHub** for every pull request, on Windows and Linux: formatting, clippy and the tests.
