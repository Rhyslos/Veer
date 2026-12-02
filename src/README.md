# src

The translator (a Rust library) and the `veer` command.

A program goes through four steps, and the mistakes found along the way are collected and shown together:

| File or folder | What it does |
| --- | --- |
| `lexer.rs` | Cuts the program's text into tokens (`token.rs`): words, numbers, text and signs. Skips spaces and comments. Text with values in it (`"{name} has {hp} hp"`) is cut into its plain pieces and the tokens of each value. |
| `parser/` | Builds the program's shape (`ast.rs`) from the tokens: `statements.rs` reads statements and blocks (`print`, variables, `is … ? then`, `loop`, `method`), `values.rs` reads values (`hp + 1`, `either …`, `name.upper()`), and `states.rs` reads states, `check` and the one-line check (`mood is? Calm: 1 \| Angry: 2`), and `modules.rs` reads modules, assemblies, their `has`, and `destroy`. Blocks made on the spot (`(int n) { … }`, `int n => …`), `new`, arrays written out (`[10, 20]`, `["sword": 10]`), items read with `[ ]` and the tool boxes (`Maths.`, `Random.`) are read with the other values. After a mistake it skips to the next statement, so every mistake is found in one go. |
| `checker/` | Finds mistakes the shape alone can't show: names it doesn't know, values of the wrong type, `stop` outside a loop, a method that can end without its `return`, a `check` that leaves out an option. It works out every value's type, and whether it might be `nothing`. `statements.rs` checks statements and methods; `values.rs` checks values and calls; `states.rs` checks states, their options, `check`, the one-line check, `in` and loops over a state's options, and works out which `when` each option goes to; `modules.rs` checks modules: what each has (with what it gets through `like`), templates and one-of-a-kind modules, `new`, fields and methods used with `.`, a module's own state, parts, `like` and `destroy`; `arrays.rs` checks arrays and grids: arrays written out, keys, items read and given values, the array and grid tools, and loops through them; `maths.rs` checks vectors (their parts, maths and tools), rotations, colours, and the tool boxes `Maths`, `Random`, `Rotation`, `Grid` and `Vector3`. |
| `luau/` | Writes the checked program as Luau (`mod.rs` for its shape, `statements.rs`, `values.rs`, `modules.rs` for modules and blocks made on the spot, `arrays.rs` for arrays and grids, and `maths.rs` for vectors and the tool boxes), keeping each statement on its Veer line number, so a problem found while running names the right line. The helpers every translated program uses are in four Luau files joined into one: `runtime.luau` (nothing, numbers, text, states and modules), `arrays.luau` (arrays and grids), `maths.luau` (vectors, rotations, colours, `Maths` and `Random`) and `kinds.luau` (showing, comparing and checking values whose type is only known while running). |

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
- **A module** is a table in `C` (`C.Dog`) holding its methods and `__own`, which gives a new one the fields its `has` says. It's made between the pieces like a state; at the end, `V.ready(C)` joins each module to the one it's built on with `like`, and the one-of-a-kind modules are made, before any piece runs. A module made from it is a table with `C.Dog` as its metatable, so `pet:v_bark()` finds the method, its own first and then the ones it's built on. Its fields are `pet.v_name`; inside its methods it's `self`.
- **`destroy`** empties a module and gives it a metatable that counts it as `nothing` (`V.gone`), then destroys its parts, which an assembly keeps in `__parts`. So living modules cost nothing extra; `== nothing`, `??`, `like` and text ask `V.gone`, and anything else done with a destroyed module stops the program with a plain message.
- **A block made on the spot** is a Luau function. A block in braces is written with its own writer, so each of its statements stays on its Veer line even inside the line that holds it.
- **A `bigInt`** is a table of 7-digit pieces, with its own adding, taking away, multiplying, remainder and comparing in `runtime.luau`.
- **An array** is a Luau table with a metatable that says what its items are (`int`, `Dog`, or `any` for a plain `Array`). One that only uses positions is a plain Luau list, item 0 at `[1]`: written out it's `V.list({10, 20, 30}, "int")`, and `scores[0]` is `V.get(v_scores, 0)`. The first time it gets a chosen key, or loses an item from the middle, `arrays.luau` empties the same table and fills it in the fuller form: its keys in order, each key's item, and each key's place. So everything holding the array sees the switch, and arrays that never need it cost nothing extra. Removing the last item keeps a list a list. An item that is `nothing` is kept as `V.NONE`, so it still has its key.
- **A plain `Array`** keeps a `float` in a small box (`V.boxf`), since Luau can't tell `3.0` from `3`; what's taken out of it into a typed place is checked by `V.as_int` and the like, which stop the program with a plain message when it's the wrong type.
- **A grid** is a table with its width, height and one list of squares, row by row.
- **Vectors, rotations and colours** are small tables that are never changed once made, so they behave like numbers: `at.y: 0;` makes a new vector and gives it to `at`. A rotation keeps its degrees and, underneath, a quaternion, the form that never gets stuck.

As Veer grows, each step grows with it: new tokens in the lexer, new statements in the parser and `ast.rs`, new checks in the checker, and new Luau in the writer and the runtime.
