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
