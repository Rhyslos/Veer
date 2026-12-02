# Veer

Veer is a new game-first programming language, designed from scratch by Rhyslos with Claude's help. It was called "Lust 3" while it had no name: Veer is meant to be a slightly matured Lust, with the same spirit, tidier.

It follows [Lust 2](https://github.com/Rhyslos/Lust), but starts over: only what's written in this repository's rulebook is part of the language. Lust 2 stays as it is and is used here only as a reference.

Veer programs are translated into [Luau](https://luau.org), the fast Lua made by Roblox, which runs them. The translator is written in Rust.

## What works today (version 0.1)

Version 0.1 lays the groundwork: the `veer` command, and the smallest part of the language.

- **Statements end with `;`,** and **`--` starts a comment** that runs to the end of the line.
- **Every file ends with `end` on its last line.** A missing `end`, a `;` after it, or anything written after it is pointed out.
- **`print( … )` shows text and numbers,** several at once split by `,`, which show on one line with spaces between them:

```
-- hello.vr
print("Hello");
print("hp:", 12, "speed:", 1.5);   -- hp: 12 speed: 1.5
print(3.0);                        -- a float always shows its point: 3.0
end
```

- **Mistakes are found before anything runs,** every one of them at once, each with its line, in plain words. Then: "Nothing was run."

Everything else in the rulebook (variables, questions, states, modules and the rest) comes in the next versions, one milestone at a time. Using it now gives a plain message saying it isn't ready yet.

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
