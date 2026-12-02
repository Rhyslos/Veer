# Changelog

What each version of Veer added, newest first.

## 0.1.0: Groundwork

The first version: the `veer` command and the smallest part of the language.

- **The `veer` command:** `veer run <file.vr>` runs a program, `veer check <file.vr>` looks for mistakes without running (`--json` writes them for editors such as Ledger: file, line, column and message), and `veer --version`.
- **Programs run on Luau,** built into `veer` itself, so there's nothing else to install.
- **The language so far:** statements ending with `;`, `--` comments, `end` on a file's last line, and `print( … )` of text and numbers. A `float` always shows its point (`3.0`), with up to 15 digits.
- **Mistakes in plain words,** every one found before running, each with its line; then "Nothing was run."
- **The translator is a Rust library too,** so an engine can use it.
- **Tests:** `cargo test` runs every program in `tests/run` and `tests/mistakes` against what it should give, plus a test that random and broken programs never crash the translator.
- **Checks on GitHub** for every pull request, on Windows and Linux: formatting, clippy and the tests.
