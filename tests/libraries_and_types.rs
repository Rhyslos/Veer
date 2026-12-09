//! Libraries (decision 178) and modules that take a type (decision 179) through the library's
//! own calls, as an engine uses them: programs from memory, a host's library beside a game's
//! libraries, and a program of one file whose filled-in modules come in pieces of their own.

use veer::project::{translate, translate_hosted, Host, InMemory};
use veer::run::{run_translated, Clock, Saves, Stop};

const CLOCK: Clock = Clock {
    step: Some(0.25),
    frames: Some(10),
};

/// What a translated program prints, and the problems shown while it carried on.
fn printed(program: &veer::project::Translated) -> (String, Vec<String>) {
    let mut out = Vec::new();
    let mut shown = Vec::new();
    let result = run_translated(
        program,
        &mut out,
        &mut |stop| {
            if let Stop::Problem { message, .. } = stop {
                shown.push(message)
            }
        },
        CLOCK,
        &Saves::Memory,
    );
    assert!(result.is_ok(), "{result:?}");
    (String::from_utf8(out).unwrap(), shown)
}

fn files(list: &[(&str, &str)]) -> InMemory {
    let mut files = InMemory::default();
    for (name, text) in list {
        files.files.insert(name.to_string(), text.to_string());
    }
    files
}

const POOL: &str = "module Bullet { has { int speed: 10; } }
module Pool(T) {
    has { Array(T) free: []; }
    method add(T thing) { free.add(thing); }
    method T take() { return free[5]; }
}
Pool(Bullet) bullets: new Pool;
bullets.add(new Bullet);
Pool(int) numbers: new Pool;
numbers.add(3);
print(bullets, numbers);
int n: numbers.take();
print(\"carried on\");
end
";

#[test]
fn a_program_of_one_file_with_filled_in_modules_runs_in_pieces() {
    let mut none = InMemory::default();
    let built = translate("main.vr", "main", POOL, &mut none, false);
    let program = built.result.expect("no mistakes");
    assert!(
        program.several,
        "filled-in modules come in pieces of their own"
    );
    assert_eq!(program.order, vec![0, 0, 0]);
    let (out, shown) = printed(&program);
    assert_eq!(
        out,
        "Pool(Bullet) { free: [Bullet { speed: 10 }] } Pool(int) { free: [3] }\ncarried on\n"
    );
    // A problem inside a filled-in module names the line it's written on.
    assert_eq!(shown.len(), 1, "{shown:?}");
    assert!(shown[0].contains("free"), "{shown:?}");
}

#[test]
fn veer_translate_gives_one_chunk_that_loads_the_pieces() {
    let luau = veer::translate(POOL).expect("no mistakes");
    assert!(luau.contains("loadstring("), "{luau}");
    let program = veer::project::Translated {
        chunks: vec![luau],
        several: false,
        order: vec![0],
        tests: Vec::new(),
        renamed: Vec::new(),
        debug: None,
        shape: None,
        host_modules: None,
    };
    let (out, shown) = printed(&program);
    assert!(out.starts_with("Pool(Bullet) { free: ["), "{out}");
    assert!(out.ends_with("carried on\n"), "{out}");
    assert_eq!(shown.len(), 1, "{shown:?}");
    // Each piece keeps its own lines: the problem is on line 5, in `take`.
    let mut none = InMemory::default();
    let built = translate("main.vr", "main", POOL, &mut none, false);
    let mut out = Vec::new();
    let mut lines = Vec::new();
    let _ = run_translated(
        &built.result.unwrap(),
        &mut out,
        &mut |stop| {
            if let Stop::Problem { line, .. } = stop {
                lines.push(line)
            }
        },
        CLOCK,
        &Saves::Memory,
    );
    assert_eq!(lines, vec![Some(5)]);
}

#[test]
fn libraries_come_from_memory_too() {
    let main = "import Greeter from \"hello-kit\";\nnew Greeter.hi();\nend\n";
    let mut files = files(&[
        (
            "libraries/hello-kit/main",
            "import twice from \"parts/twice\";\nexport module Greeter { method hi() { print(twice(\"hi\")); } }\nend\n",
        ),
        (
            "libraries/hello-kit/parts/twice",
            "export method string twice(string s) { return s + s; }\nend\n",
        ),
    ]);
    let built = translate("main.vr", "main", main, &mut files, false);
    let program = built.result.unwrap_or_else(|m| panic!("{m:?}"));
    assert_eq!(printed(&program).0, "hihi\n");
    assert!(built
        .names
        .iter()
        .any(|n| n.contains("libraries/hello-kit/parts/twice")));
}

#[test]
fn a_library_named_like_the_hosts_library_is_a_mistake() {
    let main = "import Thing from \"game\";\nend\n";
    let mut files = files(&[
        ("game", "export module Thing { }\nmodule Entity { }\nend\n"),
        ("libraries/game/main", "export module Thing { }\nend\n"),
    ]);
    let host = Host {
        library: "game".into(),
        fields: vec![("entity".into(), "Entity".into())],
    };
    let built = translate_hosted("main.vr", "main", main, &mut files, false, &host);
    let mistakes = built.result.err().expect("a mistake");
    assert!(
        mistakes[0]
            .message
            .contains("library called `game` (in `libraries/game/`)"),
        "{mistakes:?}"
    );
}

#[test]
fn files_written_before_libraries_have_no_folders() {
    struct Old;
    impl veer::project::Files for Old {
        fn read(&mut self, name: &str) -> Option<(String, String)> {
            (name == "kit").then(|| ("kit.vr".into(), "export int x: 4;\nend\n".into()))
        }
        fn folder(&self) -> String {
            "the project".into()
        }
    }
    let built = translate(
        "main.vr",
        "main",
        "import x from \"kit\";\nprint(x);\nend\n",
        &mut Old,
        false,
    );
    assert_eq!(printed(&built.result.unwrap()).0, "4\n");
}

#[test]
fn a_library_file_checked_on_its_own_is_named_from_the_game() {
    let folder = std::env::temp_dir().join(format!("veer-library-{}", std::process::id()));
    let kit = folder.join("libraries").join("kit");
    std::fs::create_dir_all(&kit).unwrap();
    std::fs::write(folder.join("main.vr"), "end\n").unwrap();
    std::fs::write(kit.join("main.vr"), "end\n").unwrap();
    std::fs::write(kit.join("part.vr"), "end\n").unwrap();
    let (found, name) = veer::project::project_folder(&kit.join("part.vr"));
    assert_eq!(found, folder);
    assert_eq!(name, "libraries/kit/part");
    let _ = std::fs::remove_dir_all(&folder);
}
