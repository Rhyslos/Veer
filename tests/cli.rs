//! The `veer` command itself, run as a user would.

use std::path::Path;
use std::process::{Command, Output};

fn veer(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_veer"))
        .args(args)
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests"))
        .output()
        .expect("veer runs")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace("\r\n", "\n")
}

#[test]
fn version() {
    let out = veer(&["--version"]);
    assert!(out.status.success());
    assert_eq!(
        text(&out.stdout),
        format!("Veer {}\n", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn run_prints_to_the_screen() {
    let out = veer(&["run", "run/hello.vr"]);
    assert!(out.status.success());
    assert_eq!(text(&out.stdout), "Hello\n");
    assert!(out.stderr.is_empty());
}

#[test]
fn run_with_mistakes_runs_nothing() {
    let out = veer(&["run", "mistakes/missing_semicolon.vr"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    let err = text(&out.stderr);
    assert!(
        err.starts_with("mistakes/missing_semicolon.vr, line 1: "),
        "{err}"
    );
    assert!(err.ends_with("Nothing was run.\n"), "{err}");
}

#[test]
fn check_with_no_mistakes() {
    let out = veer(&["check", "run/hello.vr"]);
    assert!(out.status.success());
    assert_eq!(text(&out.stdout), "No mistakes found in run/hello.vr.\n");
}

#[test]
fn check_lists_mistakes_and_counts_them() {
    let out = veer(&["check", "mistakes/after_end.vr"]);
    assert_eq!(out.status.code(), Some(1));
    let printed = text(&out.stdout);
    assert!(
        printed.starts_with("mistakes/after_end.vr, line 3: "),
        "{printed}"
    );
    assert!(printed.ends_with("1 mistake found.\n"), "{printed}");
}

#[test]
fn check_json_gives_file_line_column_and_message() {
    let out = veer(&["check", "--json", "mistakes/missing_semicolon.vr"]);
    assert_eq!(out.status.code(), Some(1));
    let printed = text(&out.stdout);
    assert!(printed.starts_with("[\n  {\"kind\": \"mistake\", \"file\": \"mistakes/missing_semicolon.vr\", \"line\": 1, \"column\": 13, \"message\": \"A `;` is missing"), "{printed}");
    assert!(printed.ends_with("}\n]\n"), "{printed}");
}

#[test]
fn check_json_flag_can_come_last() {
    let out = veer(&["check", "run/hello.vr", "--json"]);
    assert!(out.status.success());
    assert_eq!(text(&out.stdout), "[]\n");
}

#[test]
fn a_missing_file_is_said_plainly() {
    let out = veer(&["run", "no-such-file.vr"]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(
        text(&out.stderr),
        "There's no file called no-such-file.vr.\n"
    );
}

#[test]
fn only_vr_files_are_veer_files() {
    let out = veer(&["run", "README.md"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out.stderr).contains("Veer files end in .vr"));
}

#[test]
fn an_unknown_command_shows_the_help() {
    let out = veer(&["fly", "hero.vr"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out.stderr).contains("veer run <file.vr>"));
}

#[test]
fn no_command_shows_the_help() {
    let out = veer(&[]);
    assert!(out.status.success());
    assert!(text(&out.stdout).contains("veer check --json <file.vr>"));
}

#[test]
fn run_with_a_fixed_step_and_a_frame_limit() {
    // Three frames of half a second each, whichever side of the file the options are.
    for args in [
        [
            "run",
            "--step",
            "0.5",
            "--frames",
            "3",
            "run/frames_limit.vr",
        ],
        [
            "run",
            "run/frames_limit.vr",
            "--frames",
            "3",
            "--step",
            "0.5",
        ],
    ] {
        let out = veer(&args);
        assert!(out.status.success(), "{}", text(&out.stderr));
        assert_eq!(
            text(&out.stdout),
            "turned 45.0\nturned 90.0\nturned 135.0\n"
        );
    }
}

#[test]
fn run_in_real_time_ends_when_nothing_is_left() {
    // A timer waits a tenth of a second of real time, then nothing is left to happen.
    let out = veer(&["run", "run/real_time.vr"]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(text(&out.stdout), "start\nlater\n");
}

#[test]
fn run_options_that_make_no_sense_are_explained() {
    let out = veer(&["run", "--step", "fast", "run/hello.vr"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out.stderr).starts_with("`--step` takes the seconds each frame lasts"));
    let out = veer(&["run", "--frames", "-1", "run/hello.vr"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out.stderr).starts_with("`--frames` takes the most frames to run"));
    let out = veer(&["run", "--frames", "3"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out.stderr).starts_with("`veer run` needs the file to run"));
    let out = veer(&["run", "run/hello.vr", "--fast"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(text(&out.stderr).starts_with("Veer doesn't know `--fast` after `veer run`."));
}

#[test]
fn stuck_waiting_code_stops_the_program() {
    let out = veer(&["run", "run/stops_stuck_wait.vr"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(text(&out.stderr).starts_with("run/stops_stuck_wait.vr, line 10: This waits for"));
}

/// A new, empty folder for one test, in the computer's place for temporary files.
fn fresh_folder(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("veer-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn veer_in(folder: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_veer"))
        .args(args)
        .current_dir(folder)
        .output()
        .expect("veer runs")
}

#[test]
fn saves_are_kept_between_runs_in_the_saves_folder() {
    let folder = fresh_folder("saves");
    std::fs::write(
        folder.join("main.vr"),
        "data Progress { int level; }\n\
         Progress p: Save.read(\"slot1\") ?? { level: 0 };\n\
         p.level +: 1;\n\
         Save.write(\"Slot1\", p);\n\
         print(p.level);\n\
         end\n",
    )
    .unwrap();
    for expected in ["1\n", "2\n", "3\n"] {
        let out = veer_in(&folder, &["run", "main.vr"]);
        assert_eq!(text(&out.stdout), expected, "{}", text(&out.stderr));
    }
    let saved = std::fs::read_to_string(folder.join("saves").join("slot1.json")).unwrap();
    assert_eq!(saved, "{\"veer\": 1, \"value\": {\"level\": 3}}\n");
    // Nothing half written is left behind.
    let files: Vec<_> = std::fs::read_dir(folder.join("saves")).unwrap().collect();
    assert_eq!(files.len(), 1);
    // A broken save reads as no save at all.
    std::fs::write(
        folder.join("saves").join("slot1.json"),
        "{\"veer\": 1, \"value\": {\"lev",
    )
    .unwrap();
    let out = veer_in(&folder, &["run", "main.vr"]);
    assert_eq!(text(&out.stdout), "1\n");
    // A save whose values don't fit reads as no save too.
    std::fs::write(
        folder.join("saves").join("slot1.json"),
        "{\"veer\": 1, \"value\": {\"level\": 2.5}}",
    )
    .unwrap();
    let out = veer_in(&folder, &["run", "main.vr"]);
    assert_eq!(text(&out.stdout), "1\n");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_file_inside_a_project_is_checked_with_the_project() {
    let folder = fresh_folder("project");
    std::fs::create_dir_all(folder.join("enemies")).unwrap();
    std::fs::create_dir_all(folder.join("tools")).unwrap();
    std::fs::write(
        folder.join("main.vr"),
        "import Goblin from \"enemies/goblin\";\nend\n",
    )
    .unwrap();
    std::fs::write(
        folder.join("enemies").join("goblin.vr"),
        "import walk from \"tools/paths\";\nexport module Goblin { }\nprint(walk(1));\nend\n",
    )
    .unwrap();
    std::fs::write(
        folder.join("tools").join("paths.vr"),
        "export method int walk(int n) { return n + \"x\"; }\nend\n",
    )
    .unwrap();
    // As an editor would: from inside a folder of the project, on one file.
    let out = veer_in(&folder.join("enemies"), &["check", "--json", "goblin.vr"]);
    assert_eq!(out.status.code(), Some(1));
    let json = text(&out.stdout);
    assert!(
        json.starts_with("[\n  {\"kind\": \"mistake\", \"file\": \""),
        "{json}"
    );
    assert!(
        json.contains("paths.vr\", \"line\": 1, \"column\": "),
        "{json}"
    );
    assert_eq!(json.matches("\"file\"").count(), 1, "{json}");
    // The file's own mistakes name it as it was given.
    std::fs::write(
        folder.join("enemies").join("goblin.vr"),
        "import walk from \"tools/paths\";\nexport module Goblin { }\nprint(nope);\nend\n",
    )
    .unwrap();
    std::fs::write(
        folder.join("tools").join("paths.vr"),
        "export method int walk(int n) { return n; }\nend\n",
    )
    .unwrap();
    let out = veer_in(&folder.join("enemies"), &["check", "--json", "goblin.vr"]);
    let json = text(&out.stdout);
    assert!(
        json.starts_with(
            "[\n  {\"kind\": \"mistake\", \"file\": \"goblin.vr\", \"line\": 3, \"column\": 7"
        ),
        "{json}"
    );
    let out = veer_in(&folder, &["check", "main.vr"]);
    assert_eq!(text(&out.stdout), "enemies/goblin.vr, line 3: Veer doesn't know `nope`. A variable is made with its type first, as in `int nope: 0;`.\n1 mistake found.\n".replace('/', std::path::MAIN_SEPARATOR_STR));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn veer_test_lists_each_test() {
    let folder = fresh_folder("tests");
    std::fs::write(
        folder.join("hero.vr"),
        "module Hero {\n\
         \x20   has { int hp: 10; }\n\
         \x20   method hit(int n) { hp: Maths.max(hp - n, 0); }\n\
         }\n\
         print(\"the game starts\");\n\
         test \"a hero can't go below 0 hp\" {\n\
         \x20   Hero h: new Hero;\n\
         \x20   h.hit(99);\n\
         \x20   assert h.hp == 0;\n\
         }\n\
         test \"a hit takes hp away\" {\n\
         \x20   Hero h: new Hero;\n\
         \x20   h.hit(3);\n\
         \x20   print(\"hp is\", h.hp);\n\
         \x20   assert h.hp == 6;\n\
         }\n\
         test \"time moves in a test\" {\n\
         \x20   wait 1;\n\
         \x20   Save.write(\"t\", 1);\n\
         \x20   assert Save.has(\"t\");\n\
         }\n\
         end\n",
    )
    .unwrap();
    let out = veer_in(&folder, &["test", "hero.vr"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        text(&out.stdout),
        "hero.vr:\n\
         \x20 passed: a hero can't go below 0 hp (line 6)\n\
         \x20 failed: a hit takes hp away (line 11)\n\
         \x20   | hp is 7\n\
         \x20   hero.vr, line 15: `h.hp == 6` should be true here, but h.hp is 7.\n\
         \x20 passed: time moves in a test (line 17)\n\
         \n\
         3 tests: 2 passed, 1 failed.\n"
    );
    // `veer run` leaves tests out, and saves nothing from them.
    let out = veer_in(&folder, &["run", "hero.vr"]);
    assert_eq!(text(&out.stdout), "the game starts\n");
    assert!(!folder.join("saves").exists());

    // A folder: every file with tests, and the ones with mistakes.
    std::fs::create_dir_all(folder.join("more")).unwrap();
    std::fs::write(
        folder.join("more").join("ok.vr"),
        "test \"sums\" { assert 1 + 1 == 2; }\nend\n",
    )
    .unwrap();
    std::fs::write(
        folder.join("more").join("broken.vr"),
        "test \"broken\" { assert nope; }\nend\n",
    )
    .unwrap();
    std::fs::write(folder.join("more").join("plain.vr"), "print(1);\nend\n").unwrap();
    let out = veer_in(&folder, &["test", "more"]);
    assert_eq!(out.status.code(), Some(1));
    let sep = std::path::MAIN_SEPARATOR;
    assert_eq!(
        text(&out.stdout),
        format!(
            "more{sep}broken.vr:\n\
             \x20 more{sep}broken.vr, line 1: Veer doesn't know `nope`. A variable is made with its type first, as in `int nope: 0;`.\n\
             \x20 Nothing was run.\n\
             more{sep}ok.vr:\n\
             \x20 passed: sums (line 1)\n\
             \n\
             1 test: 1 passed, and 1 file with mistakes didn't run.\n"
        )
    );

    // No tests at all.
    let out = veer_in(&folder, &["test", "more/plain.vr"]);
    assert!(out.status.success());
    assert!(
        text(&out.stdout).contains("No tests here."),
        "{}",
        text(&out.stdout)
    );
    let out = veer_in(&folder, &["test", "--frames", "3", "hero.vr"]);
    assert_eq!(out.status.code(), Some(2));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn hints_are_shown_by_check_but_dont_stop_anything() {
    let folder = fresh_folder("hints");
    let file = folder.join("main.vr");
    std::fs::write(
        &file,
        "int n: 3;\nloop (int i in n..0) { print(i); }\nend\n",
    )
    .unwrap();
    let file = file.display().to_string();
    let out = veer(&["check", &file]);
    assert!(out.status.success());
    let printed = text(&out.stdout);
    assert!(
        printed.contains("main.vr, line 2: Hint: `n..0` is worked out"),
        "{printed}"
    );
    assert!(
        printed.ends_with(&format!("No mistakes found in {file}.\n")),
        "{printed}"
    );
    let out = veer(&["check", "--json", &file]);
    assert!(out.status.success());
    let json = text(&out.stdout);
    assert!(
        json.starts_with("[\n  {\"kind\": \"hint\", \"file\": "),
        "{json}"
    );
    assert!(json.contains("\"line\": 2, \"column\": 16"), "{json}");
    // Running isn't held up, and shows no hint.
    let out = veer(&["run", &file]);
    assert!(out.status.success());
    assert_eq!(text(&out.stdout), "");
    assert_eq!(text(&out.stderr), "");
}

#[test]
fn hints_for_a_missing_keys_fallback_and_a_private_fields_hints() {
    let folder = fresh_folder("hints-020");
    let file = folder.join("main.vr");
    std::fs::write(
        &file,
        "module Goblin {\n    has {\n        private int rage: 0 (0..9);\n    }\n}\n\
         Array(int) prices: [\"sword\": 10];\nprint(prices[\"pear\"] ?? 0);\nend\n",
    )
    .unwrap();
    let file = file.display().to_string();
    let out = veer(&["check", &file]);
    assert!(out.status.success());
    let printed = text(&out.stdout);
    assert!(
        printed.contains(
            "main.vr, line 3: Hint: `rage` is private, so a Properties panel doesn't show it"
        ),
        "{printed}"
    );
    assert!(
        printed.contains(
            "main.vr, line 7: Hint: `prices[\"pear\"]` stops this piece of code when it's \
             missing: `??` only gives the fallback for an item that holds `nothing`, not for a \
             key that isn't there. Write `prices.get(\"pear\", 0)` to get the fallback either \
             way."
        ),
        "{printed}"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn without_strict_problems_are_shown_and_the_game_carries_on() {
    let folder = fresh_folder("carries-on");
    let file = folder.join("main.vr");
    std::fs::write(
        &file,
        "int x: nothing;\nmethod hit() { print(x + 1); }\nhit();\nhit();\nprint(\"still here\");\nend\n",
    )
    .unwrap();
    let out = veer(&["run", &file.display().to_string()]);
    // The run still ends with 1, as a problem happened.
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stdout), "still here\n");
    let errors = text(&out.stderr);
    assert_eq!(
        errors.matches("line 2: x is nothing").count(),
        1,
        "{errors}"
    );
    assert!(!errors.contains("The program stopped."), "{errors}");
}

#[test]
fn with_strict_a_problem_stops_the_program() {
    let folder = fresh_folder("strict");
    let file = folder.join("main.vr");
    std::fs::write(
        &file,
        "strict;\nint x: nothing;\nmethod hit() { print(x + 1); }\nhit();\nprint(\"never\");\nend\n",
    )
    .unwrap();
    let out = veer(&["run", &file.display().to_string()]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(text(&out.stdout), "");
    let errors = text(&out.stderr);
    assert!(errors.contains("main.vr, line 3: x is nothing"), "{errors}");
    assert!(errors.ends_with("The program stopped.\n"), "{errors}");
    // Anywhere but main.vr, `strict;` is a mistake.
    let other = folder.join("other.vr");
    std::fs::write(&other, "strict;\nend\n").unwrap();
    let out = veer(&["check", &other.display().to_string()]);
    assert_eq!(out.status.code(), Some(1));
    assert!(text(&out.stdout).contains("goes only at the top of `main.vr`"));
}

#[test]
fn quit_ends_the_program() {
    let folder = fresh_folder("quit");
    let file = folder.join("main.vr");
    std::fs::write(
        &file,
        "single module Spinner { update { print(\"spin\"); quit; } }\nend\n",
    )
    .unwrap();
    let out = veer(&["run", &file.display().to_string()]);
    assert!(out.status.success());
    assert_eq!(text(&out.stdout), "spin\n");
}

#[test]
fn tests_fail_at_any_problem_and_end_at_quit() {
    let folder = fresh_folder("test-problems");
    let file = folder.join("hero.vr");
    std::fs::write(
        &file,
        "int x: nothing;\nmethod bad() { print(x + 1); }\n\
         test \"a problem in a method fails\" { bad(); print(\"never\"); }\n\
         test \"quit ends a test\" { print(\"bye\"); wait 0.5; quit; }\nend\n",
    )
    .unwrap();
    let out = veer(&["test", &file.display().to_string()]);
    assert_eq!(out.status.code(), Some(1));
    let printed = text(&out.stdout);
    assert!(
        printed.contains("failed: a problem in a method fails (line 3)"),
        "{printed}"
    );
    assert!(printed.contains("line 2: x is nothing"), "{printed}");
    assert!(!printed.contains("never"), "{printed}");
    assert!(
        printed.contains("passed: quit ends a test (line 4)\n    | bye\n"),
        "{printed}"
    );
    assert!(
        printed.ends_with("2 tests: 1 passed, 1 failed.\n"),
        "{printed}"
    );
}

/// `veer` with `input` on standard input.
fn veer_with_input(args: &[&str], input: &str) -> Output {
    use std::io::Write as _;
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_veer"))
        .args(args)
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("veer runs");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn format_lays_out_files_and_folders() {
    let folder = fresh_folder("format");
    std::fs::create_dir_all(folder.join("inner")).unwrap();
    std::fs::write(folder.join("a.vr"), "int x:1;print(x);\nend").unwrap();
    std::fs::write(folder.join("inner/b.vr"), "print(1);\nend\n").unwrap();
    std::fs::write(folder.join("broken.vr"), "print(1)\nend\n").unwrap();
    let f = folder.to_string_lossy().into_owned();

    // --check lists what would change, and changes nothing.
    let out = veer_in(&folder, &["format", "--check", &f]);
    assert_eq!(out.status.code(), Some(1));
    let printed = text(&out.stdout);
    assert!(printed.contains("a.vr would change."), "{printed}");
    assert!(!printed.contains("b.vr would change."), "{printed}");
    assert!(
        printed.contains("broken.vr has mistakes, so it was left as it is."),
        "{printed}"
    );
    assert_eq!(
        std::fs::read_to_string(folder.join("a.vr")).unwrap(),
        "int x:1;print(x);\nend"
    );

    // Without it, files are laid out, and a file with mistakes is left alone.
    let out = veer_in(&folder, &["format", &f]);
    assert_eq!(out.status.code(), Some(1), "the broken file still counts");
    assert_eq!(
        std::fs::read_to_string(folder.join("a.vr")).unwrap(),
        "int x: 1;\nprint(x);\nend\n"
    );
    assert_eq!(
        std::fs::read_to_string(folder.join("broken.vr")).unwrap(),
        "print(1)\nend\n"
    );

    // One file that's laid out already.
    let a = folder.join("a.vr").to_string_lossy().into_owned();
    let out = veer_in(&folder, &["format", "--check", &a]);
    assert!(out.status.success());
    assert_eq!(text(&out.stdout), "Every file is laid out already.\n");
}

#[test]
fn format_stdin_writes_the_layout_out() {
    let out = veer_with_input(&["format", "--stdin"], "print( 1 ) ;\nend");
    assert!(out.status.success());
    assert_eq!(text(&out.stdout), "print(1);\nend\n");

    let out = veer_with_input(&["format", "--stdin"], "print(1)\nend");
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    let err = text(&out.stderr);
    assert!(
        err.starts_with("(standard input), line 1: A `;` is missing"),
        "{err}"
    );

    let out = veer(&["format"]);
    assert_eq!(out.status.code(), Some(2));
    let out = veer(&["format", "--stdin", "run/hello.vr"]);
    assert_eq!(out.status.code(), Some(2));
    let out = veer(&["format", "--sideways", "run/hello.vr"]);
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn info_gives_json_for_editors() {
    let out = veer(&["info", "run/hello.vr"]);
    assert!(out.status.success());
    let json = text(&out.stdout);
    assert!(json.starts_with("{\n  \"format\": 1,\n"), "{json}");
    assert!(json.contains("\"file\": \"run/hello.vr\""), "{json}");
    assert!(json.contains("\"tools\": ["), "{json}");

    // --json is allowed, as with `veer check`, and a program with mistakes still gives JSON.
    let out = veer(&["info", "--json", "mistakes/after_end.vr"]);
    assert!(out.status.success());
    assert!(text(&out.stdout).contains("\"kind\": \"mistake\""));

    // --stdin: what's in the editor, not yet saved.
    let out = veer_with_input(
        &["info", "--stdin", "run/hello.vr"],
        "int lives: 3;\nprint(lives);\nend",
    );
    assert!(out.status.success());
    let json = text(&out.stdout);
    assert!(json.contains("\"name\": \"lives\", \"kind\": \"variable\", \"type\": \"int\""));
    assert!(json.contains(
        "{\"file\": \"run/hello.vr\", \"line\": 2, \"column\": 7, \"length\": 5, \"definition\": 0}"
    ));

    let out = veer(&["info"]);
    assert_eq!(out.status.code(), Some(2));
    let out = veer(&["info", "nowhere.vr"]);
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn a_line_after_destroy_self_gets_a_hint() {
    let folder = fresh_folder("hints-021");
    let file = folder.join("main.vr");
    std::fs::write(
        &file,
        "module Goblin {\n    method die() {\n        destroy self;\n        print(\"gone\");\n    \
         }\n}\nend\n",
    )
    .unwrap();
    let file = file.display().to_string();
    let out = veer(&["check", &file]);
    assert!(out.status.success());
    let printed = text(&out.stdout);
    assert!(
        printed.contains(
            "main.vr, line 4: Hint: This line never runs: `destroy self;` above it (line 3) ends \
             this code. Move it above `destroy self;`, or take it out."
        ),
        "{printed}"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn saving_a_module_names_the_fields_it_leaves_out() {
    let folder = fresh_folder("hints-022");
    let file = folder.join("main.vr");
    std::fs::write(
        &file,
        "module Goblin { }\nassembly Door {\n    has {\n        Goblin owner: nothing;\n    }\n}\n\
         assembly Hero {\n    has {\n        int hp: 3;\n        Goblin target: nothing;\n        \
         Array(Goblin) foes: [];\n        Door front;\n    }\n}\nHero h: new Hero;\n\
         Save.write(\"hero\", h);\nend\n",
    )
    .unwrap();
    let file = file.display().to_string();
    let out = veer(&["check", &file]);
    assert!(out.status.success());
    let printed = text(&out.stdout);
    assert!(
        printed.contains(
            "main.vr, line 16: Hint: `target`, `front.owner` and `foes` hold other modules, so \
             they aren't saved: `target` and `front.owner` come back as nothing, and `foes` comes \
             back empty."
        ),
        "{printed}"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_module_read_from_an_older_save_gets_its_new_fields_starting_values() {
    let folder = fresh_folder("saves-022");
    let file = folder.join("main.vr");
    let before = "module Hero {\n    has {\n        int hp: 3;\n        int gone: 1;\n    }\n}\n\
                  Hero h: new Hero { hp: 7 };\nSave.write(\"hero\", h);\nend\n";
    std::fs::write(&file, before).unwrap();
    let file_name = file.display().to_string();
    let out = veer(&["run", &file_name]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    let saved = std::fs::read_to_string(folder.join("saves").join("hero.json")).unwrap();
    assert!(saved.contains("\"module\": \"Hero\""), "{saved}");
    // The module gains a field and loses one: the new one starts as written, the old one is
    // left out, quietly.
    let after =
        "module Hero {\n    has {\n        int hp: 3;\n        string name: \"Bo\";\n    }\n\
                 }\nHero h: Save.read(\"hero\");\nprint(h.hp, h.name);\nend\n";
    std::fs::write(&file, after).unwrap();
    let out = veer(&["run", &file_name]);
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(text(&out.stdout), "7 Bo\n");
    let _ = std::fs::remove_dir_all(&folder);
}

/// A game with a library in its `libraries/` folder (0.25): `veer test` and `veer format` on
/// the game's folder go through the library's files too, each checked as part of the game,
/// `veer check` on a library's own file finds the game around it, and a library's `strict;`
/// is a hint.
#[test]
fn libraries_work_with_test_format_and_check() {
    let folder = fresh_folder("libraries");
    let kit = folder.join("libraries").join("kit");
    std::fs::create_dir_all(kit.join("parts")).unwrap();
    std::fs::write(
        folder.join("main.vr"),
        "import twice from \"kit\";\nprint(twice(2));\nend\n",
    )
    .unwrap();
    std::fs::write(
        kit.join("main.vr"),
        "strict;\nimport half from \"parts/half\";\nexport method int twice(int n) { return n * 2; }\n\ntest \"twice doubles\" {\n    assert twice(3) == 6;\n    assert half(6) == 3;\n}\nend\n",
    )
    .unwrap();
    std::fs::write(
        kit.join("parts").join("half.vr"),
        "export method int half(int n) {\n    return (n / 2).floor();\n}\nend\n",
    )
    .unwrap();
    let out = veer_in(&folder, &["run", "main.vr"]);
    assert_eq!(text(&out.stdout), "4\n", "{}", text(&out.stderr));
    let out = veer_in(&folder, &["test", "."]);
    let shown = text(&out.stdout);
    assert!(shown.contains("passed: twice doubles"), "{shown}");
    assert_eq!(out.status.code(), Some(0), "{shown}");
    let out = veer_in(&folder, &["format", "."]);
    let shown = text(&out.stdout);
    assert!(shown.contains("main.vr laid out."), "{shown}");
    let laid = std::fs::read_to_string(kit.join("main.vr")).unwrap();
    assert!(
        laid.contains("export method int twice(int n) {\n    return n * 2;\n}"),
        "{laid}"
    );
    let part = kit.join("parts").join("half.vr").display().to_string();
    let out = veer_in(&folder, &["check", &part]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stdout));
    let out = veer_in(&folder, &["check", "main.vr"]);
    assert!(
        text(&out.stdout).contains("Hint: `strict;` in a library has no effect"),
        "{}",
        text(&out.stdout)
    );
    let _ = std::fs::remove_dir_all(&folder);
}
