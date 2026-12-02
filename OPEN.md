# Open questions

Gaps the rulebook still needs filled, each with Claude's recommendation. The project lead decides; once a question is answered, it moves into the rulebook and DECISIONS.md and leaves this file.

## Small gaps found while deciding the basics

### 15. How a float looks as text

For example whether `3.0` joins as `"3"` or `"3.0"`, and how many digits `1 / 3` shows.

## Comfort for making games (the project lead, 2026-12-02)

Veer counts as ready for making games when writing one is comfortable, not just possible. These groups are to be designed, in this order:

1. **Time made easy:** timers (`after 2 { }`, `every 0.5 { }`), cooldowns, and tweens (sliding a value smoothly, with easing curves).
2. **Writing less:** ranges (`0..10`), array tools (`find`, `sort`, `sum`, `min`/`max`, `first`/`last`, `shuffle`, `any`/`all`, counting with a rule), text tools (case, contains, split, decimals and padding), a one-line choice between two values, default values for method values, named values in calls.
3. **Game data:** tables (`cArray`), grids, saving and loading. (Records became data blocks, decision 83.)
4. **Finding problems:** errors and `try`, `assert`, watching values live, built-in tests.
5. **States doing more:** values on options are done, as attached data blocks (decision 85). Still to decide: Lust's allowed moves (`Locked -> Shut`) and starting in a state (`new Hero in Phase.Fighting`).

Things for the engine rather than the language (input, collisions, scenes, sound, animation, camera, particles, pausing, tile maps, pathfinding) are designed when Veer and the engine meet.

## Next: things games will need

### 7. Tables: cArray

The table type, with rows and columns, built on arrays.

### 8. A brace in text

With values in text, `{` starts a value. How to write a plain `{` inside text: recommended `\{`.

### 10. Waiting: the rest

The rest of reacting over time is in the rulebook (section 14). Still open:

- Stopping `async` work by hand (Lust had `start gate = …;` and `cancel gate;`).
- Waiting for several pieces of `async` work at once: all of them, or the first.
- Whether code at the top of a file can `await`.
- A time limit on `wait { … }` (Lust had `or after 5`).

### 11. Sharing between files

How one file uses what another file has.
