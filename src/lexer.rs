//! The lexer cuts a program's text into tokens, skipping spaces and comments.

use crate::mistake::{Mistakes, Pos};
use crate::token::{Kind, Token, SIGNS};

/// The tokens of a program, in order. Anything that can't be a token is reported and skipped.
pub fn lex(source: &str, mistakes: &mut Mistakes) -> Vec<Token> {
    let mut lexer = Lexer {
        chars: source.chars().collect(),
        at: 0,
        line: 1,
        column: 1,
        tokens: Vec::new(),
        mistakes,
    };
    // A mark some Windows editors put at the very start of a file; it isn't part of the program.
    if lexer.peek(0) == Some('\u{feff}') {
        lexer.at = 1;
    }
    lexer.run();
    lexer.tokens
}

struct Lexer<'m> {
    chars: Vec<char>,
    at: usize,
    line: usize,
    column: usize,
    tokens: Vec<Token>,
    mistakes: &'m mut Mistakes,
}

impl Lexer<'_> {
    fn peek(&self, ahead: usize) -> Option<char> {
        self.chars.get(self.at + ahead).copied()
    }

    fn pos(&self) -> Pos {
        Pos::new(self.line, self.column)
    }

    /// Moves past one letter, keeping track of lines and columns.
    fn bump(&mut self) -> Option<char> {
        let c = self.peek(0)?;
        self.at += 1;
        if c == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        Some(c)
    }

    fn push(&mut self, kind: Kind, pos: Pos, last: Pos) {
        self.tokens.push(Token { kind, pos, last });
    }

    fn run(&mut self) {
        // Where a run of signs Veer doesn't know started, so it's reported once, not per letter.
        let mut unknown_run = false;
        while let Some(c) = self.peek(0) {
            let pos = self.pos();
            let known = self.next_token(c, pos);
            if !known {
                if !unknown_run {
                    self.mistakes.add(pos, unknown_sign(c));
                }
                self.bump();
            }
            unknown_run = !known;
        }
    }

    /// Reads one token (or space, or comment) starting with `c`. False if `c` starts nothing.
    fn next_token(&mut self, c: char, pos: Pos) -> bool {
        if c.is_whitespace() {
            self.bump();
        } else if c == '-' && self.peek(1) == Some('-') {
            while self.peek(0).is_some_and(|c| c != '\n') {
                self.bump();
            }
        } else if c.is_ascii_digit() {
            self.number(pos);
        } else if c.is_ascii_alphabetic() || c == '_' {
            let mut word = String::new();
            let mut last = pos;
            while let Some(c) = self
                .peek(0)
                .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
            {
                last = self.pos();
                word.push(c);
                self.bump();
            }
            self.push(Kind::Word(word), pos, last);
        } else if c == '"' {
            self.text(pos);
        } else if let Some(sign) = self.sign() {
            for _ in 1..sign.chars().count() {
                self.bump();
            }
            let last = self.pos();
            self.bump();
            self.push(Kind::Sign(sign), pos, last);
        } else {
            return false;
        }
        true
    }

    fn sign(&self) -> Option<&'static str> {
        SIGNS.iter().copied().find(|sign| {
            sign.chars()
                .enumerate()
                .all(|(i, c)| self.peek(i) == Some(c))
        })
    }

    /// `3` or `1.5`. A point only belongs to the number when a digit follows it, so `1..6`
    /// and `3.round()` read as a number and then signs.
    fn number(&mut self, pos: Pos) {
        let mut written = String::new();
        let mut last = pos;
        let mut digits = |lexer: &mut Self, written: &mut String| {
            while let Some(c) = lexer.peek(0).filter(char::is_ascii_digit) {
                last = lexer.pos();
                written.push(c);
                lexer.bump();
            }
        };
        digits(self, &mut written);
        let is_float =
            self.peek(0) == Some('.') && self.peek(1).is_some_and(|c| c.is_ascii_digit());
        if is_float {
            written.push('.');
            self.bump();
            digits(self, &mut written);
            // Every run of digits, with one point between, is a number Rust can read.
            let value = written.parse::<f64>().unwrap_or(f64::INFINITY);
            self.push(Kind::Float(value), pos, last);
        } else {
            self.push(Kind::Int(written.parse::<u64>().ok()), pos, last);
        }
    }

    /// Text in double quotes, on one line.
    fn text(&mut self, pos: Pos) {
        self.bump();
        let mut text = String::new();
        // One brace mistake per text is enough.
        let mut brace_seen = false;
        loop {
            let here = self.pos();
            match self.peek(0) {
                None | Some('\n') => {
                    self.mistakes.add(
                        pos,
                        "This text isn't closed: it needs a `\"` at its end, on the same line.",
                    );
                    self.push(Kind::Text(text), pos, here);
                    return;
                }
                Some('"') => {
                    self.bump();
                    self.push(Kind::Text(text), pos, here);
                    return;
                }
                Some('\\') => match self.peek(1) {
                    // A backslash at the end of a line: the text isn't closed, said above.
                    None | Some('\n') | Some('\r') => {
                        self.bump();
                    }
                    Some(c) => {
                        if c.is_alphanumeric() {
                            self.mistakes.add(
                                here,
                                format!(
                                    "`\\{c}` isn't part of Veer. A backslash takes the sign \
                                     after it as it is, as in `\\{{` or `\\\"`."
                                ),
                            );
                        }
                        self.bump();
                        self.bump();
                        text.push(c);
                    }
                },
                Some(c) => {
                    if (c == '{' || c == '}') && !brace_seen {
                        brace_seen = true;
                        self.mistakes.add(
                            here,
                            "Values in text, like `{name}`, aren't ready yet in this version \
                             of Veer. For a plain brace, write `\\{` or `\\}`.",
                        );
                    }
                    self.bump();
                    text.push(c);
                }
            }
        }
    }
}

fn unknown_sign(c: char) -> String {
    match c {
        '\'' => "Text goes in double quotes: \"like this\".".to_string(),
        '!' => "`!` isn't part of Veer. To turn a question round, write `not`.".to_string(),
        c if !c.is_ascii() => {
            format!("`{c}` isn't part of Veer here. Letters like it can go in text and comments.")
        }
        c => format!("`{c}` isn't part of Veer."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(source: &str) -> (Vec<Kind>, Vec<crate::Mistake>) {
        let mut mistakes = Mistakes::default();
        let tokens = lex(source, &mut mistakes);
        (
            tokens.into_iter().map(|t| t.kind).collect(),
            mistakes.into_sorted(),
        )
    }

    #[test]
    fn numbers_words_and_signs() {
        let (k, m) = kinds("print(3, 1.5); -- a comment\nend");
        assert!(m.is_empty());
        assert_eq!(
            k,
            vec![
                Kind::Word("print".into()),
                Kind::Sign("("),
                Kind::Int(Some(3)),
                Kind::Sign(","),
                Kind::Float(1.5),
                Kind::Sign(")"),
                Kind::Sign(";"),
                Kind::Word("end".into()),
            ]
        );
    }

    #[test]
    fn a_point_needs_a_digit_after_it() {
        let (k, _) = kinds("1..6 3.round");
        assert_eq!(k[0], Kind::Int(Some(1)));
        assert_eq!(k[1], Kind::Sign(".."));
        assert_eq!(k[3], Kind::Int(Some(3)));
        assert_eq!(k[4], Kind::Sign("."));
    }

    #[test]
    fn longest_sign_first() {
        let (k, _) = kinds("+: == =>");
        assert_eq!(
            k,
            vec![Kind::Sign("+:"), Kind::Sign("=="), Kind::Sign("=>")]
        );
    }

    #[test]
    fn backslash_takes_the_sign_as_it_is() {
        let (k, m) = kinds(r#""a \"b\" \{c\} \\""#);
        assert!(m.is_empty());
        assert_eq!(k, vec![Kind::Text(r#"a "b" {c} \"#.into())]);
    }

    #[test]
    fn backslash_before_a_letter_is_a_mistake() {
        let (_, m) = kinds(r#""a\nb""#);
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].pos, Pos::new(1, 3));
    }

    #[test]
    fn text_must_close_on_its_line() {
        let (_, m) = kinds("\"open\nend");
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].pos, Pos::new(1, 1));
    }

    #[test]
    fn too_big_a_whole_number_is_kept_as_none() {
        let (k, _) = kinds("99999999999999999999999");
        assert_eq!(k, vec![Kind::Int(None)]);
    }

    #[test]
    fn columns_count_letters_not_bytes() {
        let mut mistakes = Mistakes::default();
        let tokens = lex("\"é\" x", &mut mistakes);
        assert_eq!(tokens[1].pos, Pos::new(1, 5));
    }

    #[test]
    fn unknown_signs_in_a_row_are_one_mistake() {
        let (_, m) = kinds("@@@\n#");
        assert_eq!(m.len(), 2);
    }

    #[test]
    fn the_windows_start_mark_is_skipped() {
        let (k, m) = kinds("\u{feff}end");
        assert!(m.is_empty());
        assert_eq!(k, vec![Kind::Word("end".into())]);
    }
}
