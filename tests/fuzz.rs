//! Random and broken programs must never crash the translator: whatever comes in, Veer either
//! lists mistakes or writes Luau, and Luau it writes always runs.
//!
//! The random numbers come from a fixed seed, so a failure happens again on every run.

use std::fs;
use std::path::Path;

/// A small, repeatable random number maker (xorshift).
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

/// Pieces that look like Veer, and pieces that are meant to break it.
const PIECES: &[&str] = &[
    "print",
    "end",
    "(",
    ")",
    ";",
    ",",
    "\"",
    "\\",
    "{",
    "}",
    "--",
    "\n",
    "\r\n",
    " ",
    "\t",
    "1",
    "2.5",
    "-",
    ".",
    "..",
    "é",
    "🎮",
    "x",
    "int",
    "true",
    "+",
    "+:",
    "==",
    "'",
    "@",
    "0.",
    "99999999999999999999999",
    "9007199254740992",
    "\u{feff}",
    "\0",
    "Print",
    "\"a\"",
    "print(\"hi\");",
    "print(1, 2.0);",
    // New in 0.2.
    "is",
    "?",
    "then",
    "or",
    "loop",
    "stop;",
    "skip;",
    "return",
    "method",
    "lock",
    "float",
    "string",
    "bool",
    "bigInt",
    "nothing",
    "either",
    "??",
    "by",
    "in",
    "not",
    "&&",
    "||",
    ":",
    "-:",
    "*",
    "/",
    "%",
    "<",
    ">=",
    "!=",
    "=",
    "x: 1;",
    "int x: 1;",
    "x +: 1;",
    "\"{x}\"",
    "\"{\"",
    "\"}\"",
    "\"\\{\"",
    "\"{1 +}\"",
    "x.round()",
    ".upper()",
    "0..3",
    "f(",
    "f()",
    "method f() { }",
    "method int g(int a: 1) { return a; }",
    "g(a: 2)",
    "is x == 1? then { }",
    "or { }",
    "Array",
    "state",
    "[",
    "]",
    "=>",
    "|",
    "if",
    "while",
];

/// Whether a translated program ran, or stopped with one of Veer's own plain messages. A
/// message from inside Luau ("attempt to call a nil value") means Veer wrote something wrong.
fn ran_or_stopped_plainly(source: &str, luau: &str) {
    let mut out = Vec::new();
    match veer::run::run_luau(luau, &mut out) {
        Ok(()) => {}
        Err(veer::run::Stop::Problem { message, .. }) => {
            for inside in ["attempt to", "bug in Veer", "nil", "invalid"] {
                assert!(
                    !message.contains(inside),
                    "{source:?} stopped with Luau's own message: {message}\n{luau}"
                );
            }
        }
        Err(other) => panic!("{source:?}: {other:?}"),
    }
}

fn check_never_panics(source: &str) {
    let mistakes = veer::check(source);
    match veer::translate(source) {
        Ok(luau) => {
            assert!(mistakes.is_empty());
            // A loop with no way out would run forever, so programs with loops aren't run.
            if !source.contains("loop") {
                ran_or_stopped_plainly(source, &luau);
            }
        }
        Err(found) => {
            assert!(!found.is_empty());
            assert_eq!(found, mistakes);
            for m in &found {
                assert!(m.pos.line >= 1 && m.pos.column >= 1, "{source:?}: {m:?}");
                assert!(!m.message.is_empty());
            }
        }
    }
}

#[test]
fn random_pieces_never_crash() {
    let mut random = Random(0x5eed_1234_abcd_0001);
    for _ in 0..4000 {
        let count = random.below(30);
        let source: String = (0..count)
            .map(|_| PIECES[random.below(PIECES.len())])
            .collect();
        check_never_panics(&source);
    }
}

#[test]
fn random_letters_never_crash() {
    let mut random = Random(0x0dd_ba11_cafe_f00d);
    for _ in 0..2000 {
        let count = random.below(60);
        let source: String = (0..count)
            .map(|_| char::from_u32(random.below(0x3000) as u32).unwrap_or('?'))
            .collect();
        check_never_panics(&source);
    }
}

/// Every test program, broken in small random ways: letters dropped, doubled or swapped.
#[test]
fn broken_test_programs_never_crash() {
    let mut random = Random(0xbad_c0de_0000_0042);
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    for folder in ["run", "mistakes"] {
        for entry in fs::read_dir(tests.join(folder)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "vr") {
                continue;
            }
            let original: Vec<char> = fs::read_to_string(&path).unwrap().chars().collect();
            check_never_panics(&original.iter().collect::<String>());
            for _ in 0..150 {
                let mut chars = original.clone();
                for _ in 0..=random.below(4) {
                    if chars.is_empty() {
                        break;
                    }
                    let at = random.below(chars.len());
                    match random.below(3) {
                        0 => {
                            chars.remove(at);
                        }
                        1 => chars.insert(at, chars[at]),
                        _ => {
                            let other = random.below(chars.len());
                            chars.swap(at, other);
                        }
                    }
                }
                check_never_panics(&chars.iter().collect::<String>());
            }
        }
    }
}

/// Random values built from Veer's own pieces, right or wrong, so the checker and the Luau
/// writer see every mix of types and signs.
fn random_value(random: &mut Random, depth: usize) -> String {
    const SINGLE: &[&str] = &[
        "1",
        "0",
        "2.5",
        "\"a\"",
        "true",
        "nothing",
        "i",
        "f",
        "s",
        "b",
        "big",
        "g()",
        "h(1)",
        "\"{i}\"",
        "99999999999999999999",
    ];
    const SIGNS: &[&str] = &[
        "+", "-", "*", "/", "%", "==", "!=", "<", ">=", "&&", "||", "??", "..",
    ];
    if depth == 0 || random.below(3) == 0 {
        return SINGLE[random.below(SINGLE.len())].to_string();
    }
    let a = random_value(random, depth - 1);
    let b = random_value(random, depth - 1);
    match random.below(8) {
        0 => format!("-{a}"),
        1 => format!("not {a}"),
        2 => format!("({a})"),
        3 => format!("either {a}? {b} or {a}"),
        4 => format!("{a} in {b}..{a}"),
        5 => {
            const TOOLS: &[&str] = &[
                "round()",
                "floor()",
                "upper()",
                "count()",
                "int()",
                "decimals(1)",
            ];
            format!("({a}).{}", TOOLS[random.below(TOOLS.len())])
        }
        _ => format!("{a} {} {b}", SIGNS[random.below(SIGNS.len())]),
    }
}

#[test]
fn random_values_never_crash() {
    let mut random = Random(0x7e57_0f7a_1e00_0002);
    for _ in 0..3000 {
        let mut source = String::from(
            "int i: 3; float f: 1.5; string s: \"x\"; bool b: true; bigInt big: 5;\n\
             method int g() { return 2; }\nmethod float h(float x) { return x; }\n",
        );
        for _ in 0..1 + random.below(3) {
            let value = random_value(&mut random, 3);
            let statement = match random.below(6) {
                0 => format!("int r: {value};"),
                1 => format!("is {value}? then {{ print(1); }}"),
                2 => format!("string t: \"{{{value}}}\";"),
                3 => format!("i: {value};"),
                4 => format!("big +: {value};"),
                _ => format!("print({value});"),
            };
            source.push_str(&statement);
            source.push('\n');
        }
        source.push_str("end\n");
        check_never_panics(&source);
    }
}
