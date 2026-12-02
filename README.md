# Veer

Veer is a new game-first programming language, designed from scratch by Rhyslos with Claude's help. It was called "Lust 3" while it had no name: Veer is meant to be a slightly matured Lust, with the same spirit, tidier.

It follows [Lust 2](https://github.com/Rhyslos/Lust), but starts over: only what's written in this repository's rulebook is part of the language. Lust 2 stays as it is and is used here only as a reference.

Veer programs are translated into [Luau](https://luau.org), the fast Lua made by Roblox, which runs them. The translator is written in Rust.

## What works today (version 0.6)

Version 0.6 brings data blocks: named groups of plain values, like a move's speed and animation, that are copied wherever they're handed, so changing one copy never changes another. Arrays of them are tables, and attaching one to a state gives each of its options its own values. They build on the arrays and game maths from 0.5, the modules from 0.4, the states from 0.3 and the basics from 0.2.

```
-- game.vr
state Pose = [Idle, Run [Fast], Fighting];

data Move {
    float speed;
    string clip;
}

attach Move: Pose {
    Idle:     { speed: 0,   clip: "idle" };
    Run:      { speed: 6.5, clip: "run" };
    Run.Fast: { speed: 10,  clip: "sprint" };
    Fighting: { speed: 4,   clip: "fight" };
}

module Hero {
    has {
        Move move: { speed: 5, clip: "walk" };
        state: Pose.Idle;
    }
}

Move sprint: { speed: 9, clip: "sprint" };
Move copy: sprint;
copy.speed: 1;                       -- sprint keeps its 9
print(sprint, copy.speed);           -- { speed: 9.0, clip: "sprint" } 1.0

Pose pose: Pose.Run.Fast;
print(pose.clip, Pose.Run.speed);    -- sprint 6.5

data Item {
    string name;
    int amount;
}

Array(Item) bag: [
    "sword": { name: "Sword", amount: 1 },
    "apple": { name: "Apple", amount: 5 },
];
bag["apple"].amount -: 1;
print(bag.find(Item i => i.amount > 2));   -- [{ name: "Apple", amount: 4 }]
end
```

**Data blocks (new in 0.6):**

- **A shape, written once:** `data Move { float speed; string clip; }`. A data block holds plain values: numbers, text, `true`/`false`, keys, vectors, rotations, colours, state options, `nothing`, and other data blocks. Not modules, methods, arrays or grids.
- **Values written in braces take their shape from where they go:** `Move sprint: { speed: 9, clip: "sprint" };`, in a variable, a field's starting value, a method's value, an array or `==`. Every value is given (`clip: nothing` for none yet).
- **Reading and changing:** `sprint.speed`, `sprint.speed: 3;`, `hero.move.speed +: 1;`, `bag["apple"].amount -: 1;`.
- **Copied when handed over:** to a variable, a field, a method or what it gives back, or an array. Changing a copy never changes the original; modules are what's shared.
- **`==` compares every value,** and a data block shows as it's written: `{ speed: 9.0, clip: "sprint" }`.
- **Tables:** `Array(Item)` holds rows, with every array tool (`find`, `sortBy`, `count` …) and loops, and `Grid(Tile)` holds data blocks too.
- **`attach Move: Pose { … }`** gives each of a state's options its own values, read as `pose.speed` or `Pose.Run.speed`. Every option is covered, options inside options take their outer option's values unless given their own, several blocks can be attached to one state, and attached values are fixed: a change for one character lives on that character.

**Arrays (from 0.5):**

- **One type, `Array`, for lists and maps.** `Array(int)` holds only `int`s, checked before running; a plain `Array` holds anything, and what's taken out of it is checked while running (`int x: stuff[1];` stops with a plain message if it isn't an `int`).
- **Every item has a key:** positions from 0 when written as a list (`[10, 20, 30]`), or keys you choose with `:` (`["sword": 10]`, `[Gun.Pistol: 12]`, `[1: 100, 50: 900]`), mixed freely. **Keys never change by themselves**, and items stay in the order they were added.
- **Reading and changing:** `scores[0]`, `prices["shield"]: 25;`, `ammo[Gun.Pistol] -: 1;`. A key that isn't there gives `nothing`; `prices.get("pear", 0)` gives a fallback instead.
- **The array tools:** `add`, `remove`, `count`, `has`, `get`, `clear`, `find`, `first`, `any`, `all`, `count(rule)`, `sort`, `sortBy`, `sum`, `min`, `max`, `first()`, `last()`, `shuffle` and `contains`. Tools that give a list give a new one, numbered from 0.
- **Loops:** `loop (int s in scores)` and `loop (key k, int price in prices)`, with the `key` type for keys.
- **Arrays of modules** (`Array(Enemy)`) work like tables of data blocks. **A destroyed module counts as `nothing` inside an array:** tools with a rule skip it, and none hands it back.
- **`line.split(",")`** gives the pieces of text as an `Array(string)`.
- **Grids:** `Grid(int) tiles: Grid.filled(20, 10, 0);`, `tiles[3, 4]`, `tiles.width()`, `tiles.height()`, and `loop (int x, int y, int tile in tiles)`. Outside the grid gives `nothing`.

**Game maths (from 0.5):**

- **Vectors:** `Vector2` and `Vector3`, written `[0, 1, 5]`, with parts `.x`, `.y` and `.z` to read and set, `+` and `-` between them, `*` and `/` by a number, the tools `length`, `normalized`, `distanceTo`, `dot`, `cross`, `lerp`, `moveTowards` and `angleTo`, and `Vector3.up`, `Vector3.forward` and `Vector3.right`.
- **Rotations** in degrees (`Rotation facing: [0, 90, 0];`), with `facing.forward()` and `Rotation.lookAt(at, target)`.
- **Colours:** `Colour orange: [1, 0.5, 0];` or `Colour sky: "#87ceeb";` (`Color` is the same type).
- **`Maths`:** `sqrt`, `pow`, `abs`, `sign`, `min`, `max`, `clamp`, `lerp`, `moveTowards`, `wrap`, `sin`, `cos`, `atan2` (angles in degrees) and `pi`.
- **`Random`:** `int`, `float`, `chance`, `pick` and `direction`.

**Modules (from 0.4):** `module Dog { has { … } method bark() { … } }`, templates made with `new` and one-of-a-kind modules used by their names, fields and methods with `.`, a module's own state that only its own methods change, `like`, methods kept as values (`int n => n * 3`), assemblies with parts, and `destroy`, after which a module counts as `nothing` everywhere.

**States (from 0.3):** `state GameState = [MainMenu, ActiveGame [Exploration, Combat]];`, states as types, `check` and `when` covering every option, the one-line check (`mood is? Calm: "relaxed" | Angry: "furious"`), `==` for exactly an option and `in` for an option or any inside it, and loops through a state's options.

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

Reacting over time with `update`, `enter`, `exit`, events, `link` and `async` (0.7), and saving, `try`, tests and sharing between files (0.8) come in the next versions, one milestone at a time. Using them now gives a plain message saying which version they come in.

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
