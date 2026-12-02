//! Mistakes: what's wrong, and where. Collected while translating and shown all at once.

use std::fmt::Write as _;

/// A place in a file. Lines and columns count from 1; a column counts letters, not bytes.
/// `file` says which file of a program made of several files it's in (0 for the first, or
/// the only one), so places sort by file first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Pos {
    pub file: usize,
    pub line: usize,
    pub column: usize,
}

impl Pos {
    pub fn new(line: usize, column: usize) -> Pos {
        Pos {
            file: 0,
            line,
            column,
        }
    }

    /// The same place, in file number `file`.
    pub fn in_file(line: usize, column: usize, file: usize) -> Pos {
        Pos { file, line, column }
    }
}

/// One mistake, in plain words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mistake {
    pub pos: Pos,
    pub message: String,
}

/// The mistakes found so far.
#[derive(Default)]
pub struct Mistakes {
    list: Vec<Mistake>,
}

impl Mistakes {
    /// Adds a mistake, unless its line already has one: a second mistake on the same line is
    /// almost always a knock-on effect of the first, and only muddles things.
    pub fn add(&mut self, pos: Pos, message: impl Into<String>) {
        if self
            .list
            .iter()
            .any(|m| m.pos.line == pos.line && m.pos.file == pos.file)
        {
            return;
        }
        self.add_always(pos, message);
    }

    /// Adds a mistake even when its line already has one, for mistakes about the whole file
    /// (such as a missing `end`) that must never be hidden.
    pub fn add_always(&mut self, pos: Pos, message: impl Into<String>) {
        self.list.push(Mistake {
            pos,
            message: message.into(),
        });
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn into_sorted(mut self) -> Vec<Mistake> {
        self.list.sort_by_key(|m| m.pos);
        self.list
    }
}

/// Mistakes as a person reads them: `hello.vr, line 3: …`, one to a line.
pub fn as_text(file: &str, mistakes: &[Mistake]) -> String {
    as_text_in(&[file.to_string()], mistakes)
}

/// The same, for a program of several files, with each file's name by its number.
pub fn as_text_in(names: &[String], mistakes: &[Mistake]) -> String {
    let mut out = String::new();
    for m in mistakes {
        let _ = writeln!(
            out,
            "{}, line {}: {}",
            file_name(names, m.pos.file),
            m.pos.line,
            m.message
        );
    }
    out
}

fn file_name(names: &[String], file: usize) -> &str {
    names
        .get(file)
        .or(names.first())
        .map(String::as_str)
        .unwrap_or_default()
}

/// Mistakes as JSON, for editors such as Ledger: a list of
/// `{"file": …, "line": …, "column": …, "message": …}`, `[]` when there are none.
pub fn as_json(file: &str, mistakes: &[Mistake]) -> String {
    as_json_in(&[file.to_string()], mistakes)
}

/// The same, for a program of several files: each mistake names its own file.
pub fn as_json_in(names: &[String], mistakes: &[Mistake]) -> String {
    if mistakes.is_empty() {
        return "[]\n".to_string();
    }
    let mut out = String::from("[\n");
    for (i, m) in mistakes.iter().enumerate() {
        let comma = if i + 1 < mistakes.len() { "," } else { "" };
        let _ = writeln!(
            out,
            "  {{\"file\": {}, \"line\": {}, \"column\": {}, \"message\": {}}}{comma}",
            json_text(file_name(names, m.pos.file)),
            m.pos.line,
            m.pos.column,
            json_text(&m.message)
        );
    }
    out.push_str("]\n");
    out
}

/// Text as a JSON string, with the signs JSON needs escaped.
fn json_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_escapes_awkward_signs() {
        let m = vec![Mistake {
            pos: Pos::new(2, 5),
            message: "a \"quote\", a \\ and a\ttab\u{1}".into(),
        }];
        assert_eq!(
            as_json("C:\\games\\a.vr", &m),
            "[\n  {\"file\": \"C:\\\\games\\\\a.vr\", \"line\": 2, \"column\": 5, \
             \"message\": \"a \\\"quote\\\", a \\\\ and a\\ttab\\u0001\"}\n]\n"
        );
    }

    #[test]
    fn json_of_no_mistakes_is_an_empty_list() {
        assert_eq!(as_json("a.vr", &[]), "[]\n");
    }

    #[test]
    fn one_mistake_per_line() {
        let mut ms = Mistakes::default();
        ms.add(Pos::new(1, 5), "first");
        ms.add(Pos::new(1, 1), "second");
        ms.add(Pos::new(2, 2), "third");
        ms.add_always(Pos::new(2, 1), "fourth");
        let sorted = ms.into_sorted();
        let messages: Vec<&str> = sorted.iter().map(|m| m.message.as_str()).collect();
        assert_eq!(messages, ["first", "fourth", "third"]);
    }
}
