# Open questions

Gaps the rulebook still needs filled, each with Claude's recommendation. The project lead decides; once a question is answered, it moves into the rulebook and DECISIONS.md and leaves this file.

**The design of Veer's first version is complete** (2 December 2026). Nothing below blocks building it.

## Next: where Veer meets the engine

Designed when Veer and the engine meet: input (keys, mouse, controllers, actions), collisions and physics, scenes and levels, spawning, sound, animation, camera, particles, pausing and slow motion, tile maps, pathfinding.

### Starting points from the engine builder (2026-12-02)

- How a module sits on an entity: something like `this` for "my entity", and the engine's calls on it.
- Engine events arriving through `link`.
- The editor's names (clips, sounds, tags, levels) imported as states from an engine file, through `import`.
- Data blocks as what crosses to and from the engine.

## Notes for building the translator

From the engine builder's review (2026-12-02). Not rules, but how to build the rules cheaply:

- **`destroy`:** empty the module's insides and mark it gone, so a destroyed module fails when touched while living modules cost nothing extra; `== nothing` checks for both.
- **Arrays:** arrays that only use positions become plain, fast Luau lists; an array switches to the fuller form only when it gets a chosen key. Most game arrays never do.
- **Removing from the middle of a plain list** also switches it to the fuller form, since keys never change: taking key 1 from `[10, 20, 30]` leaves `[0: 10, 2: 30]`, a gap a plain list can't hold. Only removing the last item keeps it plain. The switch happens in place, in the same table, so everything holding the array sees it.
- **A destroyed module counts as `nothing` everywhere that asks:** `== nothing`, `!= nothing`, `??`, and inside arrays, as an item or as a key. Array tools like `find`, `first` and `count` must skip or report destroyed modules as `nothing`, so they never hand back a module that's gone.
- **`:` has many jobs** (setting values, keys, named values, fields, one-line checks, `link`), so error messages need care to say which one went wrong. Ledger's messages too.

## Choices made while building

Gaps the rulebook doesn't answer, filled by the smallest, least surprising choice while building the translator. Each can be changed by the project lead.

- **`print` with several values** shows them on one line with a space between: `print("hp:", 12);` shows `hp: 12`. Why: the rulebook's Grid example prints two values; a space reads most plainly. (0.1)
- **`print();`** shows an empty line. Why: harmless and handy for spacing out output. (0.1)
- **Text stays on one line;** a `"` must close it on the line it started. Why: an unclosed `"` is then caught on its own line, not pages later. (0.1)
- **A backslash before a letter or digit** (`\n`, `\t`) is a mistake, since a backslash means "take this sign as it is" and letters aren't signs. Why: keeps the rule to one meaning, and leaves `\n` free to be decided. (0.1)
- **A `{` or `}` in text** is a mistake in 0.1, saying values in text come later and `\{` writes a plain brace. Why: treating it as a plain brace now would quietly change meaning in 0.2. (0.1)
- **Very big or very small floats show with an exponent,** still with a point: `1.0e+20`, `1.0e-05` (from a quadrillion up, and below 0.0001). Why: the rulebook says up to 15 digits, which can't show these in full. (0.1)
- **A whole number too big for an `int`,** written in the program, is a mistake caught before running, not a stop while running. Why: it can be seen before running, so it is. (0.1)
- **A `-` straight before a number** makes it negative (`print(-3);`), ahead of the rest of maths in 0.2. Why: printing numbers includes negative ones. (0.1)
- **Only spaces, blank lines and comments may follow `end`,** and `end` may share its line with the last statement (`print("a"); end`). Why: comments aren't part of the program, and the rulebook asks only that `end` is on the last line. (0.1)
- **A `;` with no statement** (`print("a");;`) is a mistake. Why: it's almost always a slip, and nothing is lost. (0.1)
- **One mistake per line:** a second mistake on the same line is left out, as it's almost always a knock-on effect of the first. A missing `end` is always shown. (0.1)
- **Mistakes show the file and line** (`hero.vr, line 3: …`); `--json` adds the column, counted in letters from 1. Why: lines are what a person looks for; editors need the column. (0.1)
- **A problem while running** shows `hero.vr, line 3: …`, then "The program stopped." Why: matches mistakes, and says plainly that the program didn't finish. (0.1)
- **Names use the letters a to z (either case), digits and `_`,** starting with a letter or `_`. Other letters (`é`) work in text and comments. Why: Luau names are the same, so nothing needs renaming. (0.1)
- **`veer run` and `veer check` only take files ending in `.vr`.** Why: the rulebook says Veer files end in `.vr`. (0.1)
- **A file that isn't UTF-8 text** is refused with a plain message; the mark some Windows editors put at a file's start is skipped. (0.1)
- **`veer` ends with 0** when all went well, **1** for mistakes or a stopped program, and **2** when the command couldn't be carried out (no such file, unknown command). `--json` is only for mistakes; a missing file is said in plain text. (0.1)

## Set aside, to bring back if needed

- **Allowed moves between a state's options** (decision 101). If they come back: `moves Door { Locked -> Shut; }`, beside the state like `attach`.
- **Starting in a state:** `new Hero in Phase.Fighting` (decision 101).
- **Locking data blocks,** whole or one value at a time.
- **Marking values that might be `nothing`** (`Enemy? target`), if `nothing` crashes turn out common in testing (decisions 41 and 77).
- **`cArray`,** if arrays of data blocks fall short as tables (decision 95).
- **Kinds of problems** for `try` (Lust's `Problem`).
- **`*=` and `/=`.**
