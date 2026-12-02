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
    assert!(printed.starts_with("[\n  {\"file\": \"mistakes/missing_semicolon.vr\", \"line\": 1, \"column\": 13, \"message\": \"A `;` is missing"), "{printed}");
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
    assert!(json.starts_with("[\n  {\"file\": \""), "{json}");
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
        json.starts_with("[\n  {\"file\": \"goblin.vr\", \"line\": 3, \"column\": 7"),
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
