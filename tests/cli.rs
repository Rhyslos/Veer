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
