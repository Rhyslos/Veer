# The rulebook

The language as decided so far, and nothing more. Anything not written here isn't part of the language yet. Questions still being settled are in [OPEN.md](OPEN.md), and why each rule is here is in [DECISIONS.md](DECISIONS.md).

The examples end statements with `;` and use `--` for comments, as Lust 2 did. Both are still open questions (OPEN.md, question 4).

## 1. What the language is

- **Games first.** Apps may come later.
- **A scripting language:** programs run straight away, with no compile step. A compiled version may come once the language holds still.

## 2. Variables

A variable is declared with its type, its name and a value. It keeps that type forever.

```
int lives = 3;
float speed = 1.5;
string name = "Ada";
bool alive = true;
```

| Type | Holds |
| --- | --- |
| `int` | whole numbers |
| `bigInt` | whole numbers too big for an `int` |
| `float` | numbers with a point |
| `double` | numbers with a point, more precisely than a `float` |
| `bool` | `true` or `false` |
| `string` | text, in double quotes |

There are no sized number types: no `int8`, `uint32` and the like. What `bigInt` and `double` mean exactly in a scripting language is still open (OPEN.md, questions 2 and 3).

## 3. lock

`lock` makes a variable keep the value it starts with:

```
lock int maxLives = 3;
```

## 4. true and false

A `bool` is `true` or `false`.

## 5. Questions: is … ? then

There's no `if`. A question starts with `is` and ends with `?`, and `then` gives the block that runs when the answer is yes:

```
is lives == 0? then {
    print("Game over");
}
```

## 6. check and when

`check` goes through a state's options, with a `when` block for each:

```
check mood {
    when Calm {
        print("relaxed");
    }
    when Angry {
        print("watch out");
    }
}
```

## 7. States

A state is a list of options, and options can hold options of their own:

```
state GameState = [
    MainMenu,
    ActiveGame [
        Exploration,
        Combat
    ]
];

GameState now = GameState.MainMenu;
now = GameState.ActiveGame.Combat;
```

## 8. Classes, objects and methods

A class describes a kind of thing. Its fields are in `has { }`, and its methods follow:

```
class Dog {
    has {
        string name = "Rex";
        int hp = 10;
    }

    method bark() {
        print(name + " says woof!");
    }
}

Dog pet = new Dog { name = "Bo" };
pet:bark();
print(pet.name);
```

- `new` makes a thing from a class. The braces set fields; any field not mentioned keeps its starting value.
- `.` reads a field, and `:` calls a method.

An object is one ready-made thing, used by its name:

```
object Game {
    has {
        int score = 0;
    }

    method addPoint() {
        score = score + 1;
    }
}

Game:addPoint();
```

Everything callable is a method: inside a class or object, or on its own. The type it gives back comes first, and is left out when nothing comes back. Its values are typed.

```
method int doubleIt(int value) {
    return value * 2;
}

method greet(string who) {
    print("Hello, " + who);
}
```
