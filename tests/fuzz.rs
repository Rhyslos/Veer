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
    // New in 0.3.
    "check",
    "when",
    "Mood",
    "Mood.Calm",
    "Mood.Angry.Red",
    "is?",
    "Calm:",
    "state Mood = [Calm, Angry [Red]];",
    "Mood m: Mood.Calm;",
    "check m { when Calm { } when Angry { } }",
    "m is? Calm: 1 | Angry: 2",
    "m in Mood.Angry",
    "loop (Mood k in Mood) { }",
    // New in 0.4.
    "module",
    "assembly",
    "has",
    "new",
    "like",
    "destroy",
    "Dog",
    "module Dog { has { int hp: 3; } method bark() { print(hp); } }",
    "module Pup like Dog { method bark() { print(1); } }",
    "assembly Home { has { Dog dog; int n: 1; } }",
    "has { int hp: 3; state: Mood.Calm; }",
    "Dog d: new Dog;",
    "new Dog { hp: 1 }",
    "d.hp",
    "d.hp: 2;",
    "d.hp +: 1;",
    "d.bark()",
    "Dog.bark()",
    "destroy d;",
    "d like Pup",
    "state: Mood.Angry;",
    "int n => n",
    "(int n) { return n; }",
    "method int(int n) f: int n => n * 2;",
    "f(2)",
    "method(int n)",
    // New in 0.5.
    "Array",
    "Array(int)",
    "key",
    "Grid",
    "Vector3",
    "Rotation",
    "Colour",
    "Maths",
    "Random",
    "[1, 2]",
    "[\"a\": 1]",
    "[]",
    "Array(int) a: [1, 2];",
    "Array stuff: [1, \"x\", 2.5];",
    "a[0]",
    "a[\"k\"]: 3;",
    "a.add(3);",
    "a.remove(0);",
    "a.find(int n => n > 1)",
    "a.sortBy(int x, int y => x < y)",
    "stuff[1]",
    "loop (key k, int n in a) { print(k, n); }",
    "loop (int n in stuff) { }",
    "Grid(int) g: Grid.filled(2, 2, 0);",
    "g[1, 1]",
    "g[0, 0]: 4;",
    "Vector3 v: [0, 1, 2];",
    "v.x",
    "v.y: 3;",
    "v +: Vector3.up;",
    "Rotation r: [0, 90, 0];",
    "r.forward()",
    "Colour c: \"#ffffff\";",
    "Maths.sqrt(4)",
    "Random.int(1, 6)",
    "\"a,b\".split(\",\")",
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
        "Mood.Calm",
        "Mood.Angry.Red",
        "m",
        "Mood",
        "(m is? Calm: 1 | Angry: 2)",
        "(m is? Calm: \"a\" | Angry: nothing)",
        "d",
        "d.hp",
        "d.age()",
        "new Dog",
        "new Dog { hp: 2 }",
        "(d like Pup)",
        "Game.score",
        "rule(2)",
        "rule",
        "d.state",
        "a[0]",
        "a[\"x\"]",
        "a.count()",
        "a.sum()",
        "a.first()",
        "a.find(int n => n > 1)",
        "a.contains(2)",
        "[1, 2]",
        "[\"k\": 1]",
        "stuff[0]",
        "stuff[1]",
        "stuff.count()",
        "k",
        "g[1, 0]",
        "g.width()",
        "v",
        "v.y",
        "v.length()",
        "v * 2",
        "Vector3.up",
        "Maths.sqrt(f)",
        "Maths.pow(i, 2)",
        "Maths.clamp(i, 0, 5)",
        "Random.float()",
        "Random.pick(a)",
        "rot.forward()",
        "col",
        "s.split(\",\")",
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
        4 => match random.below(2) {
            0 => format!("{a} in {b}..{a}"),
            _ => format!("{a} in {b}"),
        },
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
             state Mood = [Calm, Angry [Red]]; Mood m: Mood.Angry.Red;\n\
             method int g() { return 2; }\nmethod float h(float x) { return x; }\n\
             module Dog { has { int hp: 3; state: Mood.Calm; } method int age() { return hp; } \
             method calm() { state: Mood.Calm; } }\n\
             module Pup like Dog { }\nmodule Game { has { int score: 1; } }\n\
             Dog d: new Pup; method int(int n) rule: int n => n + 1;\n\
             Array(int) a: [1, 2, 3]; Array stuff: [1, \"x\", 2.5, nothing]; key k: \"x\";\n\
             Grid(int) g: Grid.filled(2, 2, 1); Vector3 v: [1, 2, 3]; Rotation rot: [0, 90, 0];\n\
             Colour col: [1, 0.5, 0];\n",
        );
        for _ in 0..1 + random.below(3) {
            let value = random_value(&mut random, 3);
            let statement = match random.below(17) {
                11 => format!("a.add({value});"),
                12 => format!("a[{value}]: 1;"),
                13 => format!("stuff[0]: {value};"),
                14 => format!("v: {value};"),
                15 => format!("v.x +: {value};"),
                16 => format!("g[1, 1]: {value};"),
                8 => format!("d.hp: {value};"),
                9 => "destroy d;".to_string(),
                10 => format!("Game.score +: {value};"),
                6 => format!("m: {value};"),
                7 => format!("check {value} {{ when Calm {{ print(1); }} when Angry {{ }} }}"),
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

/// Random states, each option checked with a `check` and a one-line check that name some of
/// its options: every option must go to the most precise one that covers it.
#[test]
fn random_states_pick_the_most_precise_when() {
    let mut random = Random(0x57a7_e5e5_0000_0003);
    for _ in 0..150 {
        let mut paths = Vec::new();
        let options = random_options(&mut random, "", 0, &mut paths);
        // Every top option has a `when`, so all are covered; inner ones sometimes do.
        let whens: Vec<&String> = paths
            .iter()
            .filter(|p| !p.contains('.') || random.below(2) == 0)
            .collect();
        let mut source = format!("state S = [{options}];\nloop (S s in S) {{\n    check s {{\n");
        for w in &whens {
            source.push_str(&format!("        when {w} {{ print(\"{w}\"); }}\n"));
        }
        let picks: Vec<String> = whens.iter().map(|w| format!("{w}: \"{w}\"")).collect();
        source.push_str(&format!(
            "    }}\n    print(s is? {});\n}}\nend\n",
            picks.join(" | ")
        ));
        let mut expected = String::new();
        for p in &paths {
            let best = whens
                .iter()
                .filter(|w| p == **w || p.starts_with(&format!("{w}.")))
                .max_by_key(|w| w.len())
                .unwrap();
            expected.push_str(&format!("{best}\n{best}\n"));
        }
        let mut out = Vec::new();
        if let Err(stop) = veer::run::run(&source, &mut out) {
            panic!("{source}\n{stop:?}");
        }
        assert_eq!(String::from_utf8(out).unwrap(), expected, "{source}");
    }
}

/// Options for a random state, as written between its `[ ]`, adding each one's path to
/// `paths` in the order written.
fn random_options(
    random: &mut Random,
    outer: &str,
    depth: usize,
    paths: &mut Vec<String>,
) -> String {
    let mut written = Vec::new();
    for i in 0..1 + random.below(3) {
        let name = format!("O{depth}x{i}");
        let path = if outer.is_empty() {
            name.clone()
        } else {
            format!("{outer}.{name}")
        };
        paths.push(path.clone());
        if depth < 3 && random.below(2) == 0 {
            let inner = random_options(random, &path, depth + 1, paths);
            written.push(format!("{name} [{inner}]"));
        } else {
            written.push(name);
        }
    }
    written.join(", ")
}

/// Random modules built on one another with `like`: one of each is made, and `like` must say
/// yes exactly when the first is the second, or built on it however far back.
#[test]
fn random_like_trees_answer_like_rightly() {
    let mut random = Random(0x11fe_7ee5_0000_0004);
    for _ in 0..60 {
        let count = 2 + random.below(7);
        // Each module after the first may build on an earlier one.
        let parents: Vec<Option<usize>> = (0..count)
            .map(|i| (i > 0 && random.below(4) != 0).then(|| random.below(i)))
            .collect();
        let mut source = String::new();
        for (i, parent) in parents.iter().enumerate() {
            match parent {
                Some(p) => source.push_str(&format!("module M{i} like M{p} {{ }}\n")),
                None => source.push_str(&format!(
                    "module M{i} {{ has {{ int n: {i}; }} method int which() {{ return {i}; }} }}\n"
                )),
            }
        }
        for i in 0..count {
            source.push_str(&format!("M{i} m{i}: new M{i};\n"));
        }
        let mut expected = String::new();
        let is_like = |mut a: usize, b: usize| loop {
            if a == b {
                return true;
            }
            match parents[a] {
                Some(p) => a = p,
                None => return false,
            }
        };
        for a in 0..count {
            for b in 0..count {
                // Only modules where one could be the other can be asked.
                if is_like(a, b) || is_like(b, a) {
                    source.push_str(&format!("print(m{a} like M{b});\n"));
                    expected.push_str(if is_like(a, b) { "true\n" } else { "false\n" });
                }
            }
        }
        source.push_str("end\n");
        let mut out = Vec::new();
        if let Err(stop) = veer::run::run(&source, &mut out) {
            panic!("{source}\n{stop:?}");
        }
        assert_eq!(String::from_utf8(out).unwrap(), expected, "{source}");
    }
}

/// Random assemblies with parts inside parts: destroying the outermost makes every part, kept
/// in a variable beforehand, count as nothing.
#[test]
fn random_assemblies_destroy_every_part() {
    let mut random = Random(0xa55e_b1e5_0000_0005);
    for _ in 0..60 {
        let count = 2 + random.below(6);
        // Each assembly's parts are assemblies made later, so there are no loops.
        let mut source = String::from("module Leaf { has { int n: 1; } }\n");
        let mut parts: Vec<Vec<(String, String)>> = Vec::new();
        for i in 0..count {
            let mut own = Vec::new();
            for j in 0..random.below(3) {
                let ty = if i + 1 < count && random.below(2) == 0 {
                    format!("A{}", i + 1 + random.below(count - i - 1))
                } else {
                    "Leaf".to_string()
                };
                own.push((format!("p{j}"), ty));
            }
            let fields: Vec<String> = own.iter().map(|(n, t)| format!("{t} {n};")).collect();
            source.push_str(&format!(
                "assembly A{i} {{ has {{ {} }} }}\n",
                fields.join(" ")
            ));
            parts.push(own);
        }
        source.push_str("A0 root: new A0;\n");
        // Every path to a part from the root, kept in its own variable.
        let mut paths = vec![("root".to_string(), 0usize)];
        let mut at = 0;
        while at < paths.len() && paths.len() < 200 {
            let (path, i) = paths[at].clone();
            for (name, ty) in &parts[i] {
                if let Some(rest) = ty.strip_prefix('A') {
                    paths.push((format!("{path}.{name}"), rest.parse().unwrap()));
                } else {
                    source.push_str(&format!("Leaf l{at}{name}: {path}.{name};\n"));
                }
            }
            at += 1;
        }
        let mut kept = Vec::new();
        for (k, (path, i)) in paths.iter().enumerate() {
            source.push_str(&format!("A{i} k{k}: {path};\n"));
            kept.push(format!("k{k}"));
        }
        source.push_str("destroy root;\n");
        let mut expected = String::new();
        for k in &kept {
            source.push_str(&format!("print({k} == nothing);\n"));
            expected.push_str("true\n");
        }
        for line in source.clone().lines() {
            if let Some(rest) = line.strip_prefix("Leaf ") {
                let name = rest.split(':').next().unwrap();
                source.push_str(&format!("print({name} == nothing);\n"));
                expected.push_str("true\n");
            }
        }
        source.push_str("end\n");
        let mut out = Vec::new();
        if let Err(stop) = veer::run::run(&source, &mut out) {
            panic!("{source}\n{stop:?}");
        }
        assert_eq!(String::from_utf8(out).unwrap(), expected, "{source}");
    }
}
