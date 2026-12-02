# Open questions

Gaps the rulebook still needs filled, each with Claude's recommendation. The project lead decides; once a question is answered, it moves into the rulebook and DECISIONS.md and leaves this file.

**The design of Veer's first version is complete** (2 December 2026). Nothing below blocks building it.

## Next: where Veer meets the engine

Designed when Veer and the engine meet: input (keys, mouse, controllers, actions), collisions and physics, scenes and levels, spawning, sound, animation, camera, particles, pausing and slow motion, tile maps, pathfinding.

## Set aside, to bring back if needed

- **Allowed moves between a state's options** (decision 101). If they come back: `moves Door { Locked -> Shut; }`, beside the state like `attach`.
- **Starting in a state:** `new Hero in Phase.Fighting` (decision 101).
- **Locking data blocks,** whole or one value at a time.
- **Marking values that might be `nothing`** (`Enemy? target`), if `nothing` crashes turn out common in testing (decisions 41 and 77).
- **`cArray`,** if arrays of data blocks fall short as tables (decision 95).
- **Kinds of problems** for `try` (Lust's `Problem`).
- **`*=` and `/=`.**
