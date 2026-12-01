# Open questions

Gaps the rulebook still needs filled, each with Claude's recommendation. The project lead decides; once a question is answered, it moves into the rulebook and DECISIONS.md and leaves this file.

## First: the basics

### 1. What runs the programs?

A scripting language needs an engine to run it.

- **Recommended: Luau,** the fast Lua made by Roblox. Solis already runs it, it's well tested, and it can be locked down safely for mods.
- Our own engine would be a large project on its own, for little gain now.

### 4. Ending statements and comments

- **Recommended: `;` ends a statement, and `--` starts a comment,** as in Lust 2. `--` is also what Luau uses.

### 5. More answers to a question

The rulebook only has `is … ? then { }`.

- **Recommended:** keep Lust 2's way of adding more branches: `or is … ? then { }` for another question, and `or { }` for everything else.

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
