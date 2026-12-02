# Changelog

What each version of Veer added, newest first.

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
