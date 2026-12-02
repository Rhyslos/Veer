//! The `veer` command: `veer run`, `veer check` and `veer --version`.

use std::process::ExitCode;

use veer::mistake::{as_json, as_text};
use veer::run::{report, run, Clock};

const HELP: &str = "\
Veer, a game-first scripting language.

  veer run <file.vr>            runs a program, in real time, until nothing is left to happen
  veer run --step 0.016 <file>  every frame takes 0.016 seconds, so runs repeat exactly
  veer run --frames 600 <file>  stops after 600 frames at most
  veer check <file.vr>          looks for mistakes, without running
  veer check --json <file.vr>   the same, written as JSON for editors
  veer --version                shows which version of Veer this is
";

/// Exit codes: 0 when all went well, 1 when the program has mistakes or stopped with a problem,
/// 2 when the command itself couldn't be carried out (a missing file, a misspelt command).
const MISTAKES: u8 = 1;
const TROUBLE: u8 = 2;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["--version"] | ["-v"] => {
            println!("Veer {}", veer::VERSION);
            ExitCode::SUCCESS
        }
        [] | ["--help"] | ["-h"] | ["help"] => {
            print!("{HELP}");
            ExitCode::SUCCESS
        }
        ["run", rest @ ..] => match run_options(rest) {
            Ok((file, clock)) => run_file(file, clock),
            Err(message) => {
                eprintln!("{message}\n\n{HELP}");
                ExitCode::from(TROUBLE)
            }
        },
        ["check", file] => check_file(file, false),
        ["check", "--json", file] | ["check", file, "--json"] => check_file(file, true),
        _ => {
            eprintln!("Veer doesn't know that command.\n\n{HELP}");
            ExitCode::from(TROUBLE)
        }
    }
}

/// The file and the clock from what follows `veer run`: `--step` and `--frames` may come
/// before or after the file.
fn run_options<'a>(args: &[&'a str]) -> Result<(&'a str, Clock), String> {
    let mut clock = Clock::real();
    let mut file = None;
    let mut at = 0;
    while at < args.len() {
        match args[at] {
            "--step" => {
                let value = args.get(at + 1).copied().unwrap_or("");
                match value.parse::<f64>() {
                    Ok(step) if step.is_finite() && step >= 0.0 => clock.step = Some(step),
                    _ => {
                        return Err(format!(
                            "`--step` takes the seconds each frame lasts, 0 or more, like \
                             `--step 0.016`; `{value}` isn't one."
                        ))
                    }
                }
                at += 2;
            }
            "--frames" => {
                let value = args.get(at + 1).copied().unwrap_or("");
                match value.parse::<u64>() {
                    Ok(frames) => clock.frames = Some(frames),
                    Err(_) => {
                        return Err(format!(
                            "`--frames` takes the most frames to run, a whole number like \
                             `--frames 600`; `{value}` isn't one."
                        ))
                    }
                }
                at += 2;
            }
            other if file.is_none() && !other.starts_with("--") => {
                file = Some(other);
                at += 1;
            }
            other => return Err(format!("Veer doesn't know `{other}` after `veer run`.")),
        }
    }
    match file {
        Some(file) => Ok((file, clock)),
        None => Err("`veer run` needs the file to run: `veer run game.vr`.".to_string()),
    }
}

fn run_file(file: &str, clock: Clock) -> ExitCode {
    let source = match read(file) {
        Ok(source) => source,
        Err(code) => return code,
    };
    let stdout = std::io::stdout();
    match run(&source, &mut stdout.lock(), clock) {
        Ok(()) => ExitCode::SUCCESS,
        Err(stop) => {
            eprint!("{}", report(file, &stop));
            ExitCode::from(MISTAKES)
        }
    }
}

fn check_file(file: &str, json: bool) -> ExitCode {
    let source = match read(file) {
        Ok(source) => source,
        Err(code) => return code,
    };
    let mistakes = veer::check(&source);
    if json {
        print!("{}", as_json(file, &mistakes));
    } else if mistakes.is_empty() {
        println!("No mistakes found in {file}.");
    } else {
        print!("{}", as_text(file, &mistakes));
        let s = if mistakes.len() == 1 { "" } else { "s" };
        println!("{} mistake{s} found.", mistakes.len());
    }
    if mistakes.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(MISTAKES)
    }
}

/// A Veer file's text, or a plain message saying why it couldn't be read.
fn read(file: &str) -> Result<String, ExitCode> {
    let trouble = |message: String| {
        eprintln!("{message}");
        Err(ExitCode::from(TROUBLE))
    };
    if !file.ends_with(".vr") {
        return trouble(format!(
            "{file} isn't a Veer file: Veer files end in .vr, like hero.vr."
        ));
    }
    match std::fs::read(file) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(source) => Ok(source),
            Err(_) => trouble(format!(
                "{file} couldn't be read as text. Save it as UTF-8 text and try again."
            )),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            trouble(format!("There's no file called {file}."))
        }
        Err(e) => trouble(format!("{file} couldn't be opened: {e}.")),
    }
}
