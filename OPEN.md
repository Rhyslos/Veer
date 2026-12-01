# Open questions

Gaps the rulebook still needs filled, each with Claude's recommendation. The project lead decides; once a question is answered, it moves into the rulebook and DECISIONS.md and leaves this file.

## First: the basics

### 1. What runs the programs?

A scripting language needs an engine to run it.

- **Recommended: Luau,** the fast Lua made by Roblox. Solis already runs it, it's well tested, and it can be locked down safely for mods.
- Our own engine would be a large project on its own, for little gain now.

### 2. float and double in a scripting language

Luau keeps every number with a point as a `double`. A `float` holds fewer digits; to behave as one, every sum would have to be rounded down to a float's size, which is slower and gains nothing until the language is compiled.

- **Recommended: only `float` for now,** holding as much as a double, and add `double` when a compiled version comes, if it's needed then.
- Or: both now, with `float` rounded on every sum, so results never change when the language is compiled.
- Not recommended: both now, but the same underneath. Results would quietly change once compiled.

### 3. How big an int can be

Luau holds whole numbers exactly up to 9,007,199,254,740,991, about nine quadrillion.

- **Recommended:** an `int` holds up to that, and going past it stops the program with a plain message rather than giving a wrong number. `bigInt` holds whole numbers of any size, and is slower.
- To check when building: whether Luau's own whole-number support makes full 64-bit `int`s cheap.

### 4. Ending statements and comments

- **Recommended: `;` ends a statement, and `--` starts a comment,** as in Lust 2. `--` is also what Luau uses.

### 5. More answers to a question

The rulebook only has `is … ? then { }`.

- **Recommended:** keep Lust 2's way of adding more branches: `or is … ? then { }` for another question, and `or { }` for everything else.

### 6. Must a check cover every option?

- **Recommended: yes.** When a state gets a new option, every `check` that forgets it is pointed out before the program runs. It's one of states' best features.

## Next: things games will need

### 7. Lists and maps

Nothing in the rulebook holds several values yet, and games need lists (enemies, items) and lookups (an item by its name). Their basic syntax should be decided soon after the basics.

### 8. Values in text

For example `"hp: {hp}"`. Lust 2 had this, and it reads well.

### 9. "No thing here yet"

A variable of a class type needs a way to say it holds nothing yet. Lust 2 used `nothing`.

### 10. Reacting over time

Events and waiting are dropped for now, but games need some way to react to what happens and to let time pass. Best decided once the basics are in place.

### 11. Sharing between files

How one file uses what another file has.

## Later

### 12. The name

"Lust 3" is a placeholder. Search for a name that clicks, rather than picking from a list.
