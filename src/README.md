# src

The translator (a Rust library) and the `veer` command.

A program goes through four steps, one file each, and the mistakes found along the way are collected and shown together:

| File | What it does |
| --- | --- |
| `lexer.rs` | Cuts the program's text into tokens (`token.rs`): words, numbers, text and signs. Skips spaces and comments. |
| `parser.rs` | Builds the program's shape (`ast.rs`) from the tokens: its statements and their values. |
| `checker.rs` | Finds mistakes the shape alone can't show (a number too big for an `int`), and works out each value's type. |
| `luau.rs` | Writes the checked program as Luau. Each statement keeps its line number, so a problem found while running names the right Veer line. |

The other files:

| File | What it holds |
| --- | --- |
| `lib.rs` | The library's front door: `check` and `translate`. |
| `mistake.rs` | A mistake (where and what), the list of them, and how they're shown: as text, or as JSON for editors. |
| `words.rs` | Veer's own words, so a word that isn't built yet is pointed out as such. |
| `runtime.luau` | The helpers every translated program uses (how `print` shows numbers, for one), written in Luau. |
| `run.rs` | Runs the Luau with Luau itself, through the `mlua` crate. Only with the `run` feature, which is on unless turned off. |
| `main.rs` | The `veer` command: `run`, `check` and `--version`. |

As Veer grows, each step grows with it: new tokens in the lexer, new statements in the parser and `ast.rs`, new checks in the checker, and new Luau in the writer and the runtime.
