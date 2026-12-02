# tests

Veer's tests. `cargo test` runs them all, along with the small tests written inside the code in `src/`.

| File or folder | What it holds |
| --- | --- |
| `run/` | Programs that should run. Each `name.vr` sits beside `name.out`: exactly what it should print. Programs named `stops_….vr` stop while running on purpose (maths with `nothing`, dividing by 0): their `.out` has what they printed, then the problem they stopped with. |
| `mistakes/` | Programs with mistakes. Each `name.vr` sits beside `name.err`: exactly the mistakes `veer run` should show, then "Nothing was run." |
| `suite.rs` | Runs every program in `run/` and `mistakes/` and compares what it gives with its `.out` or `.err` file. Every difference is listed. |
| `arrays.rs` | Arrays' two forms underneath, a plain fast list and the fuller form it switches to: random mixes of `add`, `remove`, keys given values and `clear`, made from a fixed seed, must give the same answers in both forms as a small model of the rules written in Rust (keys never change by themselves; items stay in the order added). |
| `cli.rs` | The `veer` command itself, run as a user would: `run`, `check`, `check --json`, `--version`, and what it says when something's wrong. |
| `fuzz.rs` | Random and broken programs, made from a fixed seed so any failure repeats: the translator must never crash on them, and any Luau it writes must run, or stop with one of Veer's own plain messages. One test builds random values from every type and sign, right or wrong, to reach every corner of the checker and the Luau writer; another makes random states with options inside options, and checks that a `check` and a one-line check send every option to the most precise `when`. Two more make random modules: built on each other in trees, where `like` must answer rightly for every pair, and assemblies with parts inside parts, where destroying the outermost must leave every part `nothing`. Two make random data blocks: random mixes of handing them over (to variables, an array, a field and a method) and changing values deep inside must print exactly what a model in Rust gives, where every hand-over is a copy; and random states with a data block attached, some inner options given their own values, must give each option the values of the most precise option given them. |

## Adding a test

Write `tests/run/name.vr` with `name.out` beside it, or `tests/mistakes/name.vr` with `name.err`. To have Veer write the `.out` or `.err` for you, run

```
VEER_BLESS=1 cargo test --test suite
```

and read every file it wrote before keeping it: it writes down what Veer does now, right or wrong.
