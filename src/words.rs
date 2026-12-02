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
    "lock", "is", "then", "or", "not", "check", "when", "state", "loop", "stop", "skip", "return",
    "in", "by", "either", "module", "assembly", "has", "method", "new", "like", "destroy", "data",
    "attach", "update", "enter", "exit", "event", "send", "link", "unlink", "async", "await",
    "wait", "after", "every", "all", "first", "tween", "over", "ease", "try", "error", "assert",
    "test", "export", "import", "from",
    // Ready-made tools.
    "Maths", "Random", "Save", "Ease",
];

/// Whether a word has a job in Veer.
pub fn is_veer_word(word: &str) -> bool {
    VEER_WORDS.contains(&word)
}
