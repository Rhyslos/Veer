//! Tokens: the pieces the lexer cuts a program into.

use crate::mistake::Pos;

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// A name or one of Veer's words: `print`, `end`, `lives`.
    Word(String),
    /// A whole number, as written. `None` when it's too big to hold at all.
    Int(Option<u64>),
    /// A number with a point.
    Float(f64),
    /// Text in double quotes, with its backslashes already worked out.
    Text(String),
    /// A sign: `;`, `(`, `+:` and the like.
    Sign(&'static str),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub kind: Kind,
    /// Where the token starts.
    pub pos: Pos,
    /// Where its last letter is, so a mistake can point just after it.
    pub last: Pos,
}

impl Token {
    pub fn is_sign(&self, sign: &str) -> bool {
        matches!(&self.kind, Kind::Sign(s) if *s == sign)
    }

    pub fn is_word(&self, word: &str) -> bool {
        matches!(&self.kind, Kind::Word(w) if w == word)
    }
}

/// Every sign in Veer, longest first so `+:` is found before `+`.
pub const SIGNS: &[&str] = &[
    "==", "!=", "<=", ">=", "&&", "||", "??", "=>", "+:", "-:", "..", "(", ")", "[", "]", "{", "}",
    ",", ";", ".", ":", "+", "-", "*", "/", "%", "<", ">", "=", "?", "|",
];
