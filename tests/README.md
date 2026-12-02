# tests

Veer's tests. `cargo test` runs them all, along with the small tests written inside the code in `src/`.

| File or folder | What it holds |
| --- | --- |
| `run/` | Programs that should run. Each `name.vr` sits beside `name.out`: exactly what it should print. Programs named `stops_….vr` stop while running on purpose (maths with `nothing`, dividing by 0): their `.out` has what they printed, then the problem they stopped with. They run frame after frame, every frame a quarter of a second, so timers and waiting code give the same result every time; a program whose first line is `-- veer run --step 0.5 --frames 3` runs with those instead, as `veer run` would. |
| `projects/` | Programs made of several files, a folder each. Each runs from its `main.vr`, as `veer run` would, and must give exactly its `main.out`: what it printed, then the problem it stopped with, or the mistakes it has (each naming its own file). |
| `mistakes/` | Programs with mistakes. Each `name.vr` sits beside `name.err`: exactly the mistakes `veer run` should show, then "Nothing was run." |
| `suite.rs` | Runs every program in `run/` and `mistakes/` and compares what it gives with its `.out` or `.err` file. Every difference is listed. |
| `arrays.rs` | Arrays' two forms underneath, a plain fast list and the fuller form it switches to: random mixes of `add`, `remove`, keys given values and `clear`, made from a fixed seed, must give the same answers in both forms as a small model of the rules written in Rust (keys never change by themselves; items stay in the order added). |
| `cli.rs` | The `veer` command itself, run as a user would: `run` (with `--step` and `--frames`, and in real time), `check`, `check --json`, `test`, `--version`, and what it says when something's wrong. Some tests make a project in a fresh folder of their own: saves kept between runs in its `saves` folder (and broken or ill-fitting saves read as none), `check --json` on a file deep inside a project, and `veer test` on a file and on a folder. |
| `fuzz.rs` | Random and broken programs, made from a fixed seed so any failure repeats: the translator must never crash on them, and any Luau it writes must run, or stop with one of Veer's own plain messages. One test builds random values from every type and sign, right or wrong, to reach every corner of the checker and the Luau writer; another makes random states with options inside options, and checks that a `check` and a one-line check send every option to the most precise `when`. Two more make random modules: built on each other in trees, where `like` must answer rightly for every pair, and assemblies with parts inside parts, where destroying the outermost must leave every part `nothing`. Two make random data blocks: random mixes of handing them over (to variables, an array, a field and a method) and changing values deep inside must print exactly what a model in Rust gives, where every hand-over is a copy; and random states with a data block attached, some inner options given their own values, must give each option the values of the most precise option given them. Three test time, each against a model of the frame loop in Rust: random `after` and `every` timers must run on the frame their time comes, in the right order; random moves between options inside options must run `exit` and `enter` in the right order, and only for options left or come into; and random waiting code must go on in the frame its time comes, the soonest first. Random projects of several files importing from each other, right or wrong, must translate without crashing, with every mistake naming a file that's there and no inside name showing; and random text and numbers saved and read back must come back exactly as they were. |

## Adding a test

Write `tests/run/name.vr` with `name.out` beside it, or `tests/mistakes/name.vr` with `name.err`, or a folder in `tests/projects` with its `main.vr`, the files it imports, and `main.out`. To have Veer write the `.out` or `.err` for you, run

```
VEER_BLESS=1 cargo test --test suite
```

and read every file it wrote before keeping it: it writes down what Veer does now, right or wrong.
