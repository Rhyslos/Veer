# src

The translator (a Rust library) and the `veer` command.

A program goes through four steps, and the mistakes found along the way are collected and shown together:

| File or folder | What it does |
| --- | --- |
| `lexer.rs` | Cuts the program's text into tokens (`token.rs`): words, numbers, text and signs. Skips spaces and comments. Text with values in it (`"{name} has {hp} hp"`) is cut into its plain pieces and the tokens of each value. |
| `parser/` | Builds the program's shape (`ast.rs`) from the tokens: `statements.rs` reads statements and blocks (`print`, variables, `is … ? then`, `loop`, `method`), `values.rs` reads values (`hp + 1`, `either …`, `name.upper()`), and `states.rs` reads states, `check` and the one-line check (`mood is? Calm: 1 \| Angry: 2`). After a mistake it skips to the next statement, so every mistake is found in one go. |
| `checker/` | Finds mistakes the shape alone can't show: names it doesn't know, values of the wrong type, `stop` outside a loop, a method that can end without its `return`, a `check` that leaves out an option. It works out every value's type, and whether it might be `nothing`. `statements.rs` checks statements and methods; `values.rs` checks values and calls; `states.rs` checks states, their options, `check`, the one-line check, `in` and loops over a state's options, and works out which `when` each option goes to. |
| `luau/` | Writes the checked program as Luau (`mod.rs` for its shape, `statements.rs` and `values.rs`), keeping each statement on its Veer line number, so a problem found while running names the right line. `runtime.luau` holds the helpers every translated program uses. |

The other files:

| File | What it holds |
| --- | --- |
| `lib.rs` | The library's front door: `check` and `translate`. |
| `ast.rs` | The program's shape: statements, values and types. |
| `token.rs` | The tokens the lexer makes. |
| `mistake.rs` | A mistake (where and what), the list of them, and how they're shown: as text, or as JSON for editors. |
| `words.rs` | Veer's own words, which of them this version can use, and help for words from other languages (`if`, `while`). |
| `run.rs` | Runs the Luau with Luau itself, through the `mlua` crate. Only with the `run` feature, which is on unless turned off. |
| `main.rs` | The `veer` command: `run`, `check` and `--version`. |

## How the written Luau works

- **Every Veer name gets `v_` in front** (`lives` becomes `v_lives`), so no name can clash with Luau's own words or the runtime's helpers, which the program receives as `V`.
- **The top of the file is written in pieces, between its methods,** and run once every method exists. So a method can be called above the line it's written on, and can use any variable from the top of the file.
- **A value that might be `nothing` is checked where it's used** (`V.n(lives, "lives is nothing, so 1 can't be taken from it.")`). Values that can't be `nothing`, like written numbers and sums, aren't checked, so they cost nothing extra.
- **Maths between `int`s is checked** (`V.whole(a + b)`) so going past 9,007,199,254,740,991 stops the program, as the rulebook says.
- **A state** is made between the pieces of top-level code, like a method, so any line can use it. Each option is a table of its own, found by its path (`v_GameState["ActiveGame.Combat"]`), which knows the option it's inside. So `==` is the very same table, `in` walks out from the option, and a loop goes through the options in the order written.
- **A `check`** works out its value once, then asks for each `when` whether the value is one of the options it covers. Which options each `when` covers (its own, and those inside it with no `when` of their own) is worked out before running, so nothing is searched while the program runs.
- **A `bigInt`** is a table of 7-digit pieces, with its own adding, taking away, multiplying, remainder and comparing in `runtime.luau`.

As Veer grows, each step grows with it: new tokens in the lexer, new statements in the parser and `ast.rs`, new checks in the checker, and new Luau in the writer and the runtime.
