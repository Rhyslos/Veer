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
