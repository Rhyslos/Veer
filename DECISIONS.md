# Decisions

Every decision about the language, newest last. Each says what was decided and why. A decision that changes an earlier one says which.

| # | Date | Decision | Why |
| --- | --- | --- | --- |
| 1 | 2026-12-01 | **Start from scratch, back to basics.** Only what the rulebook says is part of the language. "The same as Lust 2" means the basic syntax only, none of Lust 2's smaller rules. Everything else is dropped, kept only as a reference that can be brought back. | Lust 2 grew too many rules to keep track of, some only because other languages had them. Starting small gives the project lead control over every rule. |
| 2 | 2026-12-01 | **Games first.** Apps may come later. | One clear purpose keeps the language from growing into everything at once. The project lead still wants apps one day. |
| 3 | 2026-12-01 | **A scripting language only, for now.** A compiled version may come once the language holds still. | While the language changes, every change should be cheap: one way to run, instant starts, nothing to install. Lust 2's two outputs doubled every feature's work. |
| 4 | 2026-12-01 | **Variables are declared with their type first** (`int lives = 3;`). | The project lead likes it a lot: a variable's type is plain to see. |
| 5 | 2026-12-01 | **Number types: `int`, `bigInt`, `float`, `double`.** No sized types like `int8` or `uint32`. | Fewer types to learn. The only splits worth having are for very big whole numbers and for extra precision. |
| 6 | 2026-12-01 | **`lock` makes a value constant.** | Kept from Lust 2's basic syntax. |
| 7 | 2026-12-01 | **`true` and `false`.** | "`not true`" for false was a funny idea, but not a good one. |
| 8 | 2026-12-01 | **Questions are `is … ? then { }`, and `check` / `when` goes through a state's options.** | Kept from Lust 2's basic syntax. |
| 9 | 2026-12-01 | **States are written as in Lust 2:** a list of options, which can hold options of their own. | States stay the language's central idea. The module-per-file idea was weighed and dropped: states inside things are more flexible. |
| 10 | 2026-12-01 | **Classes, objects and methods are written as in Lust 2:** `class` with `has { }`, `object`, `new`, `.` and `:`, and `method` for everything callable. | Kept from Lust 2's basic syntax. |
| 11 | 2026-12-01 | **Only `float` for now, no `double`** (changes decision 5). A `float` holds as much as a double would. `double` may come with a compiled version. | Luau keeps every number with a point as a double. A separate `float` would mean rounding every sum, slower and gaining nothing until the language is compiled. |
| 12 | 2026-12-01 | **An `int` holds up to 9,007,199,254,740,991, and going past it stops the program with a message.** `bigInt` holds any size, more slowly. | That's as far as a scripting engine holds whole numbers exactly. Stopping is better than quietly giving a wrong number. |
| 13 | 2026-12-01 | **A `check` must cover every option of its state.** | When a state gets a new option, every `check` that forgets it is pointed out before the program runs. |
| 14 | 2026-12-01 | **`;` ends a statement, and `--` starts a comment.** | As in Lust 2, and `--` is also what Luau uses. |
| 15 | 2026-12-01 | **A question can have more answers: `or is … ? then { }`, and a last `or { }`.** | As in Lust 2: one question can cover several cases without nesting. |
| 16 | 2026-12-01 | **Programs run on Luau:** Lust 3 is translated into Luau. | Weeks of work rather than years, fast from day one, safe to lock down for mods, and already in Solis. Weighed against our own engine (full control, years of work), Lua 5.4 (real 64-bit whole numbers, a bit slower), JavaScript (faster on PC and runs in browsers, but heavy to fit into Solis and slow on consoles) and WebAssembly (near-native speed, really a compiler). The translator is kept separate so the target can change later; WebAssembly is a likely target for the compiled version. |
| 17 | 2026-12-01 | **Every file ends with `end` on its last line.** | The project lead loves it, as in Lust 2: a file plainly says where it stops, and a file cut short is noticed. |
| 18 | 2026-12-01 | **`/` always gives a `float`:** `7 / 2` is `3.5`. | Nothing surprising: beginners expect 3.5, and quietly dropping the rest is a classic hidden mistake. |
| 19 | 2026-12-01 | **`&&`, `\|\|` and `not`.** | `or` already starts extra answers to a question (`or { }`), so a sign for "either" keeps the two apart. |
| 20 | 2026-12-01 | **`+` joins text with anything:** when one side is text, the other becomes text. | Easier to write. The project lead chose it over requiring numbers to be turned into text first. |
| 21 | 2026-12-01 | **Maths `+ - * / %`, comparing `== != < > <= >=`, `print( … )` and `return`, as in Lust 2.** | Familiar and plain. `==` may change if `:` replaces `=` for setting values (OPEN.md, question 13). |
| 22 | 2026-12-01 | **No limit on periods for now.** The idea of allowing only one period when setting a value (`hero.hp = 5;` but not `hero.weapon.damage = 5;`) is set aside. | It would keep each thing in charge of its own insides, but it clashed with nested states (`GameState.ActiveGame.Combat`) and needed more rules than it was worth yet. It can come back. |
| 23 | 2026-12-01 | **Loops are written as in Lust 2:** `loop` for forever, a number of times, while a question says yes, each option of a state, and counting, with `stop;` and `skip;`. | One word for every kind of repeating is simple, and the project lead likes it. |
| 24 | 2026-12-01 | **`+=` and `-=`.** `*=` and `/=` aren't decided. | Changing a value by a little is everywhere in games (`lives -= 1;`), and the short form reads well. |
| 25 | 2026-12-01 | **One `array` type for lists and maps.** Every item has a key: positions from 0 when written as a list, or keys you choose with `=` (`["sword" = 10]`). Keys can be text, state options or whole numbers, mixed freely in one array. | The project lead wants one array to learn, not separate list and map types. Mixing was chosen over keeping each array either numbered or named, knowing PHP and Lua have trouble there; the next two rules keep it predictable. |
| 26 | 2026-12-01 | **Keys never change by themselves:** removing an item leaves every other key as it was. | Nothing moves behind your back. Renumbering would also move keys you chose yourself. |
| 27 | 2026-12-01 | **Items keep the order they were added in,** and loops follow it. | Predictable, and the same on every run. |
