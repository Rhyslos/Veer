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

### Made in 0.2

- **An `int` fits where a `float` goes,** and then shows as one (`float speed: 3;` shows `3.0`); it fits where a `bigInt` goes too. Why: the rulebook's own examples do this (`{ speed: 9 }` for a `float`), and it's never a loss. (0.2)
- **A `float` doesn't fit where an `int` goes,** anywhere, not only after `/`: the message says to round it. **A `bigInt` doesn't fit where an `int` goes,** and a `bigInt` and a `float` can't be mixed in maths. Why: each could quietly lose part of the number. (0.2)
- **`bigInt` is fully built:** `+ - * / %`, comparing, `+:` and `-:`, joining and values in text. A whole number written longer than an `int` holds is a `bigInt` only where a `bigInt` is wanted (`bigInt big: 99999999999999999999;`); anywhere else it's still a mistake, now saying to use a `bigInt`. Why: the rulebook names it as a type; it was small enough to build now. (0.2)
- **`.round()` sends halves away from 0:** `2.5` → `3`, `-2.5` → `-3`. Rounding an `int` gives it back as it is; rounding a `bigInt` is a mistake. Why: the usual school rounding. (0.2)
- **`%` takes the sign of the number divided by:** `-1 % 5` is `4`, `7 % -2` is `-1`. Why: counting round in a circle is what games use `%` for, and it's what Luau does. (0.2)
- **Dividing by 0 stops the program** (`/` and `%`), with the line and the name: "boxes is 0, and numbers can't be divided by 0." A written `0` is a mistake before running. Why: a quiet "infinity" or "not a number" would spread through the game unseen. (0.2)
- **Without `by`, a range counts up by 1, so `3..1` is empty;** counting down needs `by -1`. Why: with a range worked out from variables (`0..count - 1`), an empty range is what's wanted when `count` is 0, not a surprise countdown. (0.2)
- **Ranges hold whole numbers only:** their ends and step are `int`s, a range loop's counter is an `int`, and `is x in 1..5?` needs an `int` `x` (a `float` gets a mistake suggesting `.round()` or `x >= 1 && x <= 5`). A step of 0 is a mistake, or stops the program when worked out. Why: the rulebook says a range is "every whole number". (0.2)
- **A range only goes in a loop or after `in`;** `int r: 1..6;` is a mistake. Why: ranges aren't values of their own in the rulebook. (0.2)
- **A range loop's counter can't be changed inside the loop;** a counting loop's can. Why: the range sets it each round, so a change would do nothing, which is surprising. (0.2)
- **In a counting loop, `skip` still makes the change** (`i +: 1`) before the next round. Why: otherwise `skip` would loop forever on the same number. (0.2)
- **`< > <= >=` compare numbers only,** not text or bools. **`==` between values that can never be the same** (an `int` and text) **is a mistake.** **Comparing three at once** (`0 < hp < 10`) is a mistake saying to join two with `&&`. Why: each is almost always a slip. (0.2)
- **Which sign goes first,** from the loosest: `either`, `??`, `||`, `&&`, `not`, comparing and `in`, ranges, `+ -`, `* / %`, a `-` in front, then tools after `.`. So `not a == b` is `not (a == b)`, and `a ?? b + 1` is `a ?? (b + 1)`. Why: the usual order in other languages, so nothing reads differently. (0.2)
- **Joining text with `nothing` shows the word `nothing`,** whichever side it's on: `name +: "!"` when `name` is nothing gives `"nothing!"`. Why: the rulebook says text shows the word `nothing`; stopping would make printing a missing name crash. (0.2)
- **A variable can't be made without a value:** `int lives;` is a mistake whose message shows `int lives: nothing;`. Why: the rulebook says a variable is declared with its type, its name and a value. (0.2)
- **A name means one thing at a time:** a new variable can't take the name of one it can see (in a block around it, a method's values, or anything at the top of the file). Blocks side by side can reuse a name. Why: hiding one variable behind another of the same name is a classic hidden mistake. (0.2)
- **Variables at the top of a file must be made above the lines that use them;** methods can use any of them, and **a method can be called above where it's written.** A method that runs before a variable's line has been reached finds it `nothing`. Why: order matters for the top of a file, read top to bottom; methods are things you look up, not steps. (0.2)
- **Methods are written at the top of a file,** not inside a block or another method. Why: the rulebook only shows them there; methods inside methods aren't part of Veer. (0.2)
- **A method that gives back a value must reach a `return` on every way through it,** or it's a mistake. `return;` without a value in one that gives a value, and `return 3;` in one that gives nothing back, are mistakes too, as is `return` outside a method. Why: caught before running, rather than quietly giving back `nothing`. (0.2)
- **Default values are written out in full** (a number, text, `true`/`false` or `nothing`), not worked out from variables or calls, and **values with a default come after those without.** Why: a default that depends on other things changes without anyone seeing; and with defaults in the middle, a call without names couldn't be read. (0.2)
- **Named values are worked out in the order they're written,** then handed over in the method's order. Why: code runs in the order it reads. (0.2)
- **A method that gives nothing back can't be used as a value,** and **only a method call can be a statement on its own:** `name.upper();` is a mistake saying it doesn't change `name`, and how to keep it. Why: both are almost always slips. (0.2)
- **`stop` and `skip` outside a loop** are mistakes. **`loop n`** with `n` below 1 runs no times. Why: plain, and nothing surprising. (0.2)
- **`.count()` counts letters** (é is one); **`.upper()` and `.lower()` change only a to z.** Why: Luau's own tools; letters like é stay as they are for now. (0.2)
- **`"…".int()` reads digits with a `-` in front for minus;** `.float()` also takes one point between digits (`"1.5"`, not `"1."` or `".5"`). Spaces, exponents and anything else give `nothing`, as does a number too big for an `int`. Why: the same numbers Veer reads in a program. (0.2)
- **`.decimals(n)` takes 0 to 99 decimals,** stopping the program otherwise, and never shows `-0.00`. **`.padded(n)` puts a minus in front of the zeros:** `(-7).padded(3)` is `"-007"`. Why: what a score display expects. (0.2)
- **`-0` shows as `0`, and `-0.0` as `0.0`.** Why: a minus on nothing is confusing on screen. (0.2)
- **A method that calls itself without end** stops the program: "A method kept calling itself and never stopped, so the program ran out of room." (0.2)
- **Words from other languages** (`if`, `while`, `for`, `null`, `var`, `function`, `break`, `continue`) get a message showing how Veer says it. Not a rule: only help with a mistake. (0.2)
- **Values in text replace the 0.1 choice about braces:** `{` starts a value, and a lone `}`, an empty `{}`, or a `{` with no `}` before the text ends, is a mistake that shows `\{` and `\}`. (0.2)

### Made in 0.3

- **A `when` names one option,** and a one-line check gives one value per option: `when Calm, Busy { }` is a mistake saying to give each option its own `when`. Why: the rulebook only shows one option per `when`; Lust allowed several, but rules aren't copied across without asking. (0.3)
- **The most precise `when` wins, whatever order they're written in:** a `when` for an outer option covers the options inside it that have no `when` of their own. Why: section 14 says this for `update` (`update Battle` and `update Battle.Melee`); a check reads the same way, and order can't then hide a `when`. (0.3)
- **An outer option is a value of its own,** so a `check` with `when ActiveGame.Exploration` and `when ActiveGame.Combat` still needs `when ActiveGame` (a variable can be exactly `GameState.ActiveGame`). The message names only the outermost option missing, since its `when` covers the rest. Why: section 9 shows `now == GameState.ActiveGame` as a value it can hold. (0.3)
- **In `when` and a one-line check, options are written without the state's name** (`when Calm`, not `when Mood.Calm`), **and inner options with their path from the state** (`when ActiveGame.Combat`). `when Combat` alone is a mistake that shows the path. Why: the rulebook's examples write `when Calm`, and section 14 writes `update Battle.Melee` with its path. (0.3)
- **An option shows as text by its path from its state:** `print(now)` shows `Calm`, or `ActiveGame.Combat`. Why: short enough to show a player, and never mistaken when options inside different options share a name; it's also how a `when` names it. The full `GameState.ActiveGame.Combat` was weighed. (0.3)
- **A `check` or one-line check on `nothing` stops the program,** with a message saying to give it an option or ask first. Why: there's no option to go to, and a check has no "anything else". (0.3)
- **`in` with an option on its right stops the program when the left side is `nothing`,** as `in` with a range does; `==` just says no, as for any value. Why: the same word behaves the same way. (0.3)
- **`loop (Mood m in Mood)` goes through every option, inner ones too, in the order written,** each outer option just before the options inside it. Only a state's name goes after `in` (`in Mood.Calm` is a mistake), and the loop's variable can't be changed inside the loop, like a range's counter. Why: every option is a value a variable can hold. (0.3)
- **States are made at the top of a file, and can be used above their line,** like methods. Why: a state is a definition, not a step; a state made inside a block is a mistake. (0.3)
- **A `,` after a state's last option is allowed** (`[Calm, Angry,]`), and **an empty `[ ]` is a mistake,** for a state or an option. Why: the rulebook's arrays allow the last comma, which makes adding options one per line easy. (0.3)
- **Options side by side need different names,** but options inside different options may share one (`Red [Light], Blue [Light]`), told apart by their paths. (0.3)
- **A one-line check's values are read like `either`'s:** `either` works in one, but another one-line check inside it, or a one-line check after a sign, goes in brackets. Its values share one type (an `int` fits with `float`s, as everywhere). It may run over several lines. (0.3)
- **A state's option can be a method's default value** (`Mood m: Mood.Calm`), since it's written out in full. (0.3)
- **A name written as a type that isn't `int`, `bigInt`, `float`, `bool` or `string` must be a state's.** Otherwise it's a mistake, which says how to make it a state; modules and data blocks join it in later versions. (0.3)
- **Options can't be compared with `<` or `>`, have no tools, and can't be used in maths;** the messages say to use `==` or `in`, or to put the option in text. (0.3)
- **Problems while running that might be `nothing` say how to avoid it:** a variable gets "ask before using it: `is lives != nothing? then { … }`", anything else "give a value for nothing with `??`". Why: decision 117, every message offers the fix; the 0.1 and 0.2 messages were given fixes too. (0.3)

### Made in 0.4

- **A module's `has` comes first, and only once,** before its methods. Anything else in a module (a variable, a `print`) is a mistake saying fields go in `has` and code in a method. Why: the rulebook says "its fields in `has { }`, and its methods after them". (0.4)
- **A field's starting value is written out in full,** like a method's default: no variables, method calls or `new`. A method's name, or a block made on the spot, is fine. To start a field from something worked out, start it with `nothing` and set it after making the module. Why: one-of-a-kind modules are made before the first line runs, and a starting value that depends on other things changes without anyone seeing (as for defaults in 0.2). (0.4)
- **A field without a value** is a mistake in a `module` (the message offers `assembly` or `: nothing`), and in an `assembly` only a module field can go without one, which makes it a part. Why: a variable needs a value (0.2), and parts are only in assemblies. (0.4)
- **`new Dog { name: "Bo", hp: 3 }` splits its fields with `,`** (a last `,` is allowed), names each field once, and can't give the module's state or its parts. Why: the rulebook's data blocks use `,`; decision 101 left out starting in a state; parts are made with their assembly. (0.4)
- **Being a part makes a module a template, like `new` does,** since each assembly makes its own. So `Door.open();` is a mistake once a Door is a part anywhere, pointing at the part. (0.4)
- **A one-of-a-kind module's name is a value:** `Hero h: Boss;`, `fight(Boss);`. Why: it's one ready-made thing, and a one-of-a-kind Boss built on a template Enemy must fit where an Enemy is asked for. (0.4)
- **Inside a module's methods, a method's values and its variables can't share a name with the module's fields or methods.** Why: a name means one thing at a time (0.2); `method rename(string newName)`, not `string name`. (0.4)
- **A field or method that shares its name with something at the top of the file is a mistake only where it's used inside the module's methods,** where it would mean both. Why: a top-level `engine` and a Car's `engine` field can live side by side; the mistake shows up only where it would confuse. (0.4)
- **A module's fields and methods share one set of names,** its own and those it gets with `like`: a field and a method can't have the same name. (0.4)
- **A module built with `like` can give a field it gets a new starting value** by writing it again in its own `has` with the same type (`int hp: 6;`); the same goes for its state. A different type is a mistake. Why: methods of the same name replace the parent's, and a kind of thing starting differently (a Wizard with less hp) is the common need. (0.4)
- **A method that replaces one from `like` has the same head:** the same values (names, types and defaults) and the same type given back. Why: a Wizard fits anywhere a Hero is asked for, so a call checked against Hero's method must work on a Wizard's. (0.4)
- **`like` works between modules and assemblies alike;** a module built on an assembly gets its parts, but can't add parts of its own. (0.4)
- **A part can't be replaced** (`home.front: new Door;` is a mistake, as is `lock` on a part), but it can be destroyed, leaving `nothing`. Why: parts belong to their assembly. (0.4)
- **An assembly that would make itself through its parts** (`assembly Tree { has { Tree branch; } }`) is a mistake, pointed out once per loop. Why: it would be made for ever. (0.4)
- **Only `state: …` inside a module's own methods changes its state.** `front.state: …` is a mistake from anywhere else, even from another Door's method; the message suggests a method that changes it, or how to write one. (0.4)
- **`==` between two modules where neither is built on the other, and `is x like Y?` when neither is built on the other, are mistakes:** they could never say yes. Why: the same as `==` between an `int` and text (0.2). (0.4)
- **A module shows as its module's name:** `print(pet)` shows `Dog`, and `nothing` once it's destroyed. Why: short and plain. (0.4)
- **A module is checked as the type it's held as:** after `is hero like Wizard?`, `hero` is still a `Hero`, so `Wizard w: hero;` is a mistake, and a Wizard's own fields can't be reached through it. Why: the rulebook has no way to turn a Hero into a Wizard; the smallest choice is not to invent one. It may need a rule once games use `like` a lot. (0.4)
- **A method's type is written with its values' names** (`method int(int n)`), which only explain it: two method types are the same when their values' types and what they give back are. **A method kept as a value has no defaults and no named values:** it's called with every value, in order. Why: the rulebook writes the types with names; defaults belong to a method's own head, and a variable can hold different methods over time. (0.4)
- **A block made on the spot only goes where a method is wanted** (a method variable, field, value or `return`) and takes exactly the values its type says; `print(int n => n)` is a mistake. A one-line block needs at least one value (`() { return 3; }` has none), and can't go where the method gives nothing back. (0.4)
- **A module's own method can be kept as a value too** (`pet.bark`, or `bark` inside its methods), and stays with that module. Why: the rulebook says "an existing method", and a module's methods are methods. (0.4)
- **A method kept as a value can't be shown as text:** `print(rule)` is a mistake saying to call it. (0.4)
- **`destroy` on `nothing`, or on a module already destroyed, does nothing.** Why: two arrows hitting the same goblin in one frame is common, and stopping the game for it would surprise. (0.4)
- **A one-of-a-kind module can be destroyed too;** its name then counts as `nothing`. Why: one rule for every module. (0.4)
- **For 0.5:** the runtime's `V.gone` is how anything asks whether a value is `nothing` or a destroyed module. Arrays must use it for items and keys, so array tools (`find`, `first`, `count` …) never hand back a module that's gone. (0.4)
- **Words that come later say which version they come in,** and to leave them out for now: "`event` isn't ready yet in this version of Veer: it comes in version 0.7." Why: decision 117, every message offers a way forward. (0.4)

### Made in 0.5

- **Arrays are shared, not copied,** like modules: `Array(int) b: a;` gives `b` the very same array, and `==` between arrays asks whether it's the very same one. Why: the translator notes switch an array "in place, so everything holding the array sees it"; copying is what data blocks are for. (0.5)
- **So arrays of different item types can't stand in for each other:** an `Array(int)` doesn't fit where an `Array`, or an `Array(float)`, goes, nor the other way round. Why: both would share one array, and the plain one could put text into the `int` one. (0.5)
- **A plain `Array` keeps a `float` a `float`,** so `[1.5, 3.0]` shows as `[1.5, 3.0]`; an `int` taken out where a `float` goes is fine. **What's taken out of a plain `Array` is checked wherever it goes into a typed place:** a variable, field, method's value or `return`; a loop's variable, as the loop reaches each item; and a rule's value, as each item is handed to `find`, `sortBy` and the rest (a rule on a plain `Array` says the type it takes). `nothing` goes anywhere, as everywhere. Why: the rulebook says values from a plain `Array` are checked as they come out. (0.5)
- **A plain `Array` can't hold methods,** since what they take couldn't be checked as they come out; an `Array(method int(int n))` can. **Maths, `<` and tools on a value straight out of a plain `Array` are mistakes** saying to take it out into a typed variable first; printing it, joining it to text, `==` and `??` work as they are. (0.5)
- **A `key` can be taken out into an `int`, `string` or state variable, checked while running,** and compared with `==` to text, whole numbers and options. Why: otherwise a key could only be printed. (0.5)
- **An array written out takes its type from where it goes;** with nothing to say (`print([1, 2])`), from its items: their shared type, or a plain `Array` when they're mixed. An empty `[]` with nothing to say its type is a mistake. (0.5)
- **An array is written all as a list or all with keys;** mixing the two in one `[ ]` is a mistake, as is the same key written twice. Why: `[1, "a": 2]` reads ambiguously. (0.5)
- **A key is an `int`, text, a state's option or a `key`;** a `float` (the message says to round it), `bool`, `bigInt` or module is a mistake. So a destroyed module can never be a key; as an item, it counts as `nothing`. (0.5)
- **`add` gives one more than the largest whole-number key the array has now, or 0 when it has none** (never below 0). So removing the last item and adding gives its key again. Why: the same answer whatever form the array is in underneath. (0.5)
- **Giving a value to the key just after the last position** (`scores[3]: 40` on three items) is the same as `add`. **Removing a key that isn't there does nothing,** like `destroy` on `nothing`. (0.5)
- **An item can be `nothing`:** `[nothing, 1]` has two items, and giving an item `nothing` keeps its key. `count()`, `has`, `first()`, `last()`, `[ ]` and loops see every item; `get` gives its fallback for an item that's `nothing`. (0.5)
- **Tools skip items that are `nothing`, and destroyed modules:** `find`, `first(rule)`, `any`, `all`, `count(rule)`, `sort`, `sortBy`, `shuffle`, `sum`, `min`, `max` and `Random.pick`. So a rule is never handed something that isn't there, and no tool hands back a module that's gone. `contains(nothing)` asks whether any item is `nothing`. On an empty array, `sum()` is 0, `min()`, `max()` and `first()` are `nothing`, `any` says no and `all` says yes. (0.5)
- **A loop goes through the items the array held when the loop started:** adding or removing items inside it changes the array, but not that loop's rounds. A destroyed module comes to the loop as `nothing` rather than being skipped, so its keys still line up with `count()`. Why: removing dead enemies while looping through them is common, and mustn't upset the loop. (0.5)
- **A loop through an array has one variable (each item) or two (`key k`, then each item)**, and the key's variable is always a `key`. **A loop through a grid has three:** across, down and the square, row by row from the top row (`y` 0). A loop's own variables can't be changed inside it, like a range's counter. (0.5)
- **`sort`, `min` and `max` work on numbers and text, and `sum` on numbers.** Text goes by its letters' codes, so capitals come before small letters (`"Bo"` before `"ada"`). On a plain `Array` these are mistakes saying to use an `Array(int)` or the like. **`sortBy` keeps items in their order** when the rule doesn't put one first. (0.5)
- **An array shows as text the way it would be written:** `[10, 20]` when its keys are just 0, 1, 2… in order, and with its keys otherwise (`[0: 10, 2: 30]`). Text items show in quotes, options by their path (`[Pistol: 11]`), modules by name. (0.5)
- **`lock` on an array keeps the variable on that array;** its items can still change, as a locked module's fields can. (0.5)
- **`.split("")` gives each letter; `"".split(",")` gives `[""]`.** (0.5)
- **A grid's type says what its squares hold (`Grid(int)`).** Setting a square outside the grid stops the program (reading one gives `nothing`, as the rulebook says), as does `Grid.filled` with a size below 0. Every square starts with the same value: for an array or a module, that's the same one in every square, since they're shared. A grid's tools are `width()` and `height()`; it shows as its rows, `[[0, 0], [0, 0]]`. (0.5)
- **A vector's parts are `float`s,** so `print(at.y)` shows `1.0`. The rulebook's example comments `-- 1`; a part can hold any number, so it's a `float`, and floats always show their point. (0.5)
- **Vectors, rotations and colours are values, like numbers:** `Vector3 b: a;` is a copy, and `a.y: 0;` changes only `a`. A part can be set on a vector kept in a variable, a field or an array's item, but not on one a method gives back; `lock` on a vector keeps its parts too. (0.5)
- **`-heading` points a vector the other way, and `2 * heading` is the same as `heading * 2`;** `%` doesn't work on vectors. **`normalized()` of a vector of length 0 gives it back as it is, and `angleTo` with one gives 0.** (0.5)
- **`==` on vectors, rotations and colours compares what's in them.** Two rotations are the same when they turn things the same way: `[0, 360, 0] == [0, 0, 0]`. (0.5)
- **`Vector3.forward` is `[0, 0, 1]`** (the rulebook's heading), `up` `[0, 1, 0]` and `right` `[1, 0, 0]`. **A rotation turns around z, then x, then y,** as game engines usually do, so `[0, 90, 0]` faces `[1, 0, 0]`. The engine may need these to match it. (0.5)
- **A rotation's degrees and a colour's numbers can't be read one by one,** and a colour has no tools: the rulebook names none. Vectors, rotations and colours show as their numbers: `[0.0, 90.0, 0.0]`, a colour with its see-through last (`[1.0, 0.5, 0.0, 1.0]`). (0.5)
- **A colour's numbers written out must be from 0 to 1** (a mistake otherwise); worked out, they stop the program when outside. **A web code is `#` and six letters (0 to 9, a to f), with two more for see-through:** written out, it's checked before running, and worked-out text while running. (0.5)
- **`Maths.pow`, `abs`, `min`, `max`, `clamp` and `moveTowards` give an `int` when every value is an `int`,** and a `float` otherwise; `sign` and `wrap` give an `int`, and the rest a `float`. Why: the rulebook shows `Maths.pow(2, 3)` as `8`. The tools take `int`s and `float`s, not `bigInt`s. (0.5)
- **These stop the program, each with a plain message:** `Maths.pow` of two `int`s with a power below 0, `Maths.sqrt` of a number below 0, `Maths.clamp` with its low above its high, `Maths.wrap` with a count below 1, and `Random.int` with its low above its high. **`Maths.sin` and `cos` are exact at every quarter turn,** so `Maths.cos(90)` is `0.0`, not `6.1e-17`. (0.5)
- **Random numbers differ on every run.** `Random.int` includes both ends; `Random.pick` of an empty array (or one with only `nothing` in it) gives `nothing`. (0.5)
- **`Maths.sqrt(16)` and `Random.int(1, 6)` are worked out, so they can't be default values or fields' starting values;** `Maths.pi`, `Vector3.up` and arrays written out in full can. (0.5)
- **Arrays of data blocks** waited for data blocks in 0.6: `{ … }` in an array said so. Built in 0.6. (0.5)

### Made in 0.6

- **Data blocks can't hold arrays or grids.** Arrays and grids are shared (0.5) and data blocks are copied, so a copy would still share the array inside it, and "changing a copy never changes the original" would break. The message says to keep the array beside the data block, or to make an array of data blocks. Why: the rulebook's list of what a data block holds doesn't include arrays; saves already list "data blocks and arrays of them" separately. (0.6)
- **What a data block holds:** `int`, `bigInt`, `float`, `bool`, `string`, `key` (it holds text, an option or a whole number), vectors, rotations, colours, a state's options and other data blocks, any of them `nothing`. A data block can hold its own kind (`data Node { int n; Node next; }`), ending with `nothing`. Modules and methods are mistakes, as the rulebook says. (0.6)
- **A data block's shape gives each value's type and name only,** with no starting values: `float speed: 1;` in a `data` is a mistake. **Values written in braces give every value** (`clip: nothing` for none yet), in any order, each once; a last `,` is allowed. Why: the rulebook shows shapes without starting values, and a value left out is far more often a slip than a wish for `nothing`. (0.6)
- **A data block has at least one value;** `data Empty { }` is a mistake. Why: like an empty state's `[ ]` (0.3), it would be a shape with nothing in it. (0.6)
- **`lock` on one value inside a `data` is a mistake** (locking data blocks is set aside), but **`lock` on a variable or field holding a data block keeps all its values,** as it keeps a vector's parts (0.5): the variable keeps the value it starts with. (0.6)
- **Values in braces take their shape from where they go:** a variable, a field, a method's value or default, a `return`, a typed array or grid, `==` (from its left side), `??`, `either` and a one-line check. With nothing to say which data block (`print({ … })`, or inside a plain `Array`), it's a mistake saying to keep them in a variable of its type first. (0.6)
- **A data block is copied by never being changed:** underneath, `sprint.speed: 3;` makes a new data block with that value changed and gives it to `sprint`, as vectors do (0.5). So every hand-over (variable, field, method, what a method gives back, array, grid, a method kept as a value) is a copy without copying anything. Not a rule: how the rule is built cheaply. (0.6)
- **A value can be changed on a data block kept in a variable, a field, an array's item or a grid's square, or inside another data block kept in one** (`hero.move.at.y +: 1;`), not on one a method gives back (`make().speed: 3;` is a mistake saying to keep it first). A loop's own variable can't have its values changed, like its other changes (0.5). Changing a value of a data block that's `nothing` stops the program. (0.6)
- **A data block shows as it's written:** `{ speed: 9.0, clip: "sprint" }`, its values in the order of its shape, text in quotes, floats with their point, options by their path, and `nothing` as `nothing`. Joining it to text and `"{sprint}"` show the same. The name in front (`Move { … }`) was weighed; the written form is how arrays show too (0.5). (0.6)
- **`==` between data blocks of different shapes is a mistake** (they could never be the same, as for an `int` and text in 0.2); between the same shape it compares every value, inside inner data blocks too, and two values that are both `nothing` are the same. (0.6)
- **A data block has no tools or methods,** so `sprint.speed()` is a mistake saying to leave out the brackets; `new Move`, `like Move`, `module Pet like Move` and a data block's name used as a value are mistakes, each showing how to write its values in braces. (0.6)
- **Data blocks and `attach` are written at the top of the file,** and can be used above their line, like states (0.3). An attached value can be read on any line, even above its `attach`. (0.6)
- **In an `attach`, each option's values end with `;`,** and inner options are written with their path from the state, as in a `when` (0.3): `Run.Fast: { … };`. Giving one option its values twice is a mistake. (0.6)
- **An outer option needs its own values even when every option inside it has some,** as a `check` needs a `when` for it (0.3): a variable can be exactly `Pose.Run`. Only the outermost option left out is named. (0.6)
- **An inner option given its own values gives all of them,** like any data block written out; there's no taking some from its outer option and some of its own. Why: the smallest reading of "take their outer option's values unless they're given their own". (0.6)
- **Attached values are written out in full** (numbers, text, options, vectors, inner data blocks), not worked out from variables or calls, and can't read another attached value. Why: they're made before any line runs, like fields' starting values (0.4). (0.6)
- **The same data block attached twice to one state is a mistake,** as is two attached blocks sharing a value's name: the rulebook says `pose.speed` always means one thing. (0.6)
- **Attached values are read from any of the state's options:** a variable (`pose.speed`), an option written out (`Pose.Run.speed`), or a module's own state (`state.speed`, `hero.state.clip`). Reading one from `nothing` stops the program. A whole attached data block can't be read at once (`pose.Move`): the rulebook only reads its values. (0.6)
- **Changing an attached value is a mistake however it's reached:** `Pose.Run.speed: 3;`, `pose.speed +: 1;`, or a value deeper inside one. A copy taken out (`string clip: pose.clip;`) can be changed, as any copy can. (0.6)

## Set aside, to bring back if needed

- **Allowed moves between a state's options** (decision 101). If they come back: `moves Door { Locked -> Shut; }`, beside the state like `attach`.
- **Starting in a state:** `new Hero in Phase.Fighting` (decision 101).
- **Locking data blocks,** whole or one value at a time.
- **Marking values that might be `nothing`** (`Enemy? target`), if `nothing` crashes turn out common in testing (decisions 41 and 77).
- **`cArray`,** if arrays of data blocks fall short as tables (decision 95).
- **Kinds of problems** for `try` (Lust's `Problem`).
- **`*=` and `/=`.**
