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

- **Assemblies:** what they are, and whether they own the modules inside them. Probably best decided together with reacting over time.

### 18. Methods kept as values: the rest

- **Where a block's names come from:** in `apply({ return n + 1; }, 4)`, from the method type (`n`), or written at the call (`(int n) { return n + 1; }`). The project lead will think about it; a simple example in chat first.
- **A one-line form:** whether `{ n * 3 }` gives its value back without `return`. To explain and revisit.

### 8. A brace in text

With values in text, `{` starts a value. How to write a plain `{` inside text: recommended `\{`.

### 10. Reacting over time: the rest

`update` is in the rulebook (section 14). Still to design, in this order:

- **Entering and leaving a state:** code that runs once when a module enters an option (draw the sword) or leaves it.
- **Events, the rest** (link and unlink are decided, section 14):
  - How a module declares its events and sends one. Recommended: `event Opened();` in the module, and `send Opened();` to tell whoever is linked. The project lead is thinking about it.
  - How "tell everyone" is written, and which method hears it, for example a method with the event's name.
  - Events carrying values (`event Hit(int damage);`), and linking them to a method that takes the same values.
  - What happens to links when a module ends.
- **Waiting:** letting time pass inside a piece of code, or waiting until something is true.
- **Assemblies,** which tie in with events.

### 11. Sharing between files

How one file uses what another file has.
