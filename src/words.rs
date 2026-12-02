//! Veer's own words, from the rulebook. A word that isn't built yet is pointed out as such,
//! rather than as a name Veer doesn't know.

/// Words that have a job in Veer, built or not.
#[rustfmt::skip]
pub const VEER_WORDS: &[&str] = &[
    // Types.
    "int", "bigInt", "float", "bool", "string", "Array", "key", "Timer", "Cooldown", "Task",
    "Grid", "Vector2", "Vector3", "Rotation", "Colour", "Color",
    // Values.
    "true", "false", "nothing", "delta", "dt",
    // Statements and the words inside them.
    "print", "end",
    "lock", "is", "then", "or", "not", "check", "when", "state", "loop", "stop", "skip", "return",
    "in", "by", "either", "module", "assembly", "has", "method", "new", "like", "destroy", "data",
    "attach", "update", "enter", "exit", "event", "send", "link", "unlink", "async", "await",
    "wait", "after", "every", "all", "first", "tween", "over", "ease", "try", "error", "assert",
    "test", "export", "import", "from", "init", "quit", "strict",
    // Ready-made tools.
    "Maths", "Random", "Save", "Ease",
];

/// Words this version of Veer can already use. Every other word in [`VEER_WORDS`] comes in a
/// later version, and using it says so.
#[rustfmt::skip]
const BUILT: &[&str] = &[
    "int", "bigInt", "float", "bool", "string", "true", "false", "nothing", "print", "end", "lock",
    "is", "then", "or", "not", "loop", "stop", "skip", "return", "in", "by", "either", "method",
    "state", "check", "when", "module", "assembly", "has", "new", "like", "destroy",
    "Array", "key", "Grid", "Vector2", "Vector3", "Rotation", "Colour", "Color", "Maths",
    "Random", "data", "attach",
    // 0.7: reacting over time.
    "Timer", "Cooldown", "Task", "delta", "dt", "update", "enter", "exit", "event", "send",
    "link", "unlink", "async", "await", "wait", "after", "every", "all", "first", "tween", "over",
    "ease", "Ease",
    // 0.8: the rest.
    "try", "error", "assert", "test", "export", "import", "from", "Save",
    // 0.10: the project lead's answers.
    "init", "quit", "strict",
];

/// Tools that can follow a `.`, so `hp.round` without brackets gets a plain mistake.
#[rustfmt::skip]
pub const TOOLS: &[&str] = &[
    "round", "floor", "ceil", "decimals", "padded", "count", "upper", "lower", "contains", "split",
    "trim", "int", "float",
    // Arrays and grids.
    "add", "remove", "has", "get", "clear", "find", "first", "any", "all", "sort", "sortBy", "sum",
    "min", "max", "last", "shuffle", "width", "height",
    // Vectors and rotations.
    "length", "normalized", "distanceTo", "dot", "cross", "lerp", "moveTowards", "angleTo",
    "forward",
    // Tasks, timers and cooldowns.
    "stop", "left", "ready", "start",
];

/// Whether a word has a job in Veer.
pub fn is_veer_word(word: &str) -> bool {
    VEER_WORDS.contains(&word)
}

/// Whether a word has a job in Veer that isn't built yet.
pub fn is_later_word(word: &str) -> bool {
    is_veer_word(word) && !BUILT.contains(&word)
}

/// Veer's word with the same letters in other capitals: `print` for `Print`.
pub fn capitals_of_veer_word(word: &str) -> Option<&'static str> {
    VEER_WORDS
        .iter()
        .copied()
        .find(|known| known.eq_ignore_ascii_case(word) && *known != word)
}

/// The plain mistake for a word that comes in a later version, saying which.
pub fn not_ready(word: &str) -> String {
    match coming_in(word) {
        Some(version) => format!(
            "`{word}` isn't ready yet in this version of Veer: it comes in version {version}. \
             Leave it out for now."
        ),
        None => format!("`{word}` isn't ready yet in this version of Veer. Leave it out for now."),
    }
}

/// The version a word that isn't built yet comes in, from the plan in the brief. Every word
/// is built as of 0.8; a word added to the rulebook later gets its version here.
fn coming_in(_word: &str) -> Option<&'static str> {
    None
}

/// Words other languages use that Veer writes differently, with how Veer says them.
pub fn other_languages_word(word: &str) -> Option<&'static str> {
    Some(match word {
        "if" | "else" | "elif" | "elseif" => {
            "Veer has no `if`: questions are written `is lives == 0? then { … }`, with more \
             answers after `or`."
        }
        "while" | "for" | "foreach" | "repeat" => {
            "Veer repeats with `loop`: `loop 3 { … }`, `loop (hp > 0) { … }` or \
             `loop (int i in 0..9) { … }`."
        }
        "break" => "To leave a loop, write `stop;`.",
        "continue" => "To jump to a loop's next round, write `skip;`.",
        "function" | "func" | "fn" | "def" => {
            "Methods are written `method greet(string who) { … }`, with the type they give \
             back after `method` when they give one."
        }
        "null" | "nil" | "None" | "undefined" => "Veer writes \"no value\" as `nothing`.",
        "var" | "let" | "const" | "local" => {
            "A variable starts with its type: `int lives: 3;`. For one that never changes, \
             write `lock` in front."
        }
        _ => return None,
    })
}
