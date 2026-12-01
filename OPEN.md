# Open questions

Gaps the rulebook still needs filled, each with Claude's recommendation. The project lead decides; once a question is answered, it moves into the rulebook and DECISIONS.md and leaves this file.

## Small gaps found while deciding the basics

### 14. Rounding

`int half = 7 / 2;` is a mistake that says to round, so the language needs a way to round a `float` into an `int`: down, up, or to the nearest.

### 15. How a float looks as text

For example whether `3.0` joins as `"3"` or `"3.0"`, and how many digits `1 / 3` shows.

## Next: things games will need

### 7. Arrays: the rest

The basics are in the rulebook (section 10). Still to settle:

- **Adding to the end:** the obvious rule is that an item added without a key gets the next whole number after the biggest one so far, as positions do.
- **Removing an item,** and **counting** how many there are (Lust 2 used `#scores`).
- **Reading a key that isn't there:** stop the program, or give "nothing".
- **Going through keys and values together** (`loop (key, value in prices)`): when keys are mixed, what type is the key?
- **cArray:** the table type, with rows and columns, built on arrays.

### 17. Modules: the rest

- **Asking what something really is,** for example whether a Hero is actually a Wizard (Lust 2 wrote `is hero like Wizard?`).
- **`like` and one-of-a-kind modules:** whether a template can build on a module that's never made with `new`, and the other way round.
- **Assemblies:** what they are, and whether they own the modules inside them. Probably best decided together with reacting over time.

### 8. Values in text

For example `"hp: {hp}"`. Lust 2 had this, and it reads well.

### 9. "No thing here yet"

A variable of a class type needs a way to say it holds nothing yet. Lust 2 used `nothing`.

### 10. Reacting over time

Events and waiting are dropped for now, but games need some way to react to what happens and to let time pass. Best decided once the basics are in place.

### 11. Sharing between files

How one file uses what another file has.

## Being thought about

### 13. `:` instead of `=` for setting values?

The project lead's idea (2026-12-01): `int lives: 3;`, `new Dog { name: "Bo" }`, `lives: lives - 1;`. Not hated, not loved; still being thought about.

- **For:** reads like a list of properties inside braces and `has`. It would free `=` for comparing, so `is lives = 0?` could replace `is lives == 0?`.
- **Against:** `:` already calls methods (`pet:bark()`), so the sign would do two jobs. Changing a value (`lives: lives - 1;`) looks less like an action. In TypeScript, Python and Rust, `name: something` means a type.
- **A middle way:** keep `=` for setting, and find another way to compare if `is lives = 0?` is the part that appeals.
