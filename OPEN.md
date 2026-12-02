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

## Set aside, to bring back if needed

- **Allowed moves between a state's options** (decision 101). If they come back: `moves Door { Locked -> Shut; }`, beside the state like `attach`.
- **Starting in a state:** `new Hero in Phase.Fighting` (decision 101).
- **Locking data blocks,** whole or one value at a time.
- **Marking values that might be `nothing`** (`Enemy? target`), if `nothing` crashes turn out common in testing (decisions 41 and 77).
- **`cArray`,** if arrays of data blocks fall short as tables (decision 95).
- **Kinds of problems** for `try` (Lust's `Problem`).
- **`*=` and `/=`.**
