//! Reading a program's files, matching each `import` with what the other file exports, and
//! joining the files into one program.

use std::collections::{HashMap, HashSet};

use super::rename::{rename, Names};
use super::{as_written, Files};
use crate::ast::{Import, Program, Statement};
use crate::mistake::{Mistake, Mistakes, Pos};
use crate::token::{Kind, Piece, Token};

/// One file of a program, read and its shape built.
pub struct LoadedFile {
    /// Its name as shown in messages.
    pub shown: String,
    /// Its name from the project folder, without `.vr`: `tools/paths`.
    pub name: String,
    pub text: String,
    pub program: Program,
    /// Every word written in it, for telling whether a name another file makes is used here.
    words: HashSet<String>,
    /// For each of its imports, the number of the file it brings things in from, once found.
    from: Vec<Option<usize>>,
}

pub struct Loaded {
    pub files: Vec<LoadedFile>,
    /// A host's library (section 18), read even when no file imports it, since the host's
    /// fields have their types from it: its number, once read.
    pub host_library: Option<usize>,
}

/// Reads the first file, then every file imported, and the files those import, each once.
pub fn load(
    shown: &str,
    name: &str,
    text: &str,
    files: &mut dyn Files,
    mistakes: &mut Mistakes,
) -> Loaded {
    let mut loaded = vec![read_file(0, shown, name, text, mistakes)];
    let mut at = 0;
    while at < loaded.len() {
        let imports = loaded[at].program.imports.clone();
        let mut from = Vec::new();
        for import in &imports {
            from.push(find_file(at, import, &mut loaded, files, mistakes));
        }
        loaded[at].from = from;
        at += 1;
    }
    Loaded {
        files: loaded,
        host_library: None,
    }
}

/// Whether the program's own first file has the host's library's name (`library`), which
/// would make `import … from "game"` mean either: a plain mistake, with the fix, so the
/// program's file is never taken for the library. `shown` is the file as the person sees it.
pub fn clashes_with_host_library(
    loaded: &Loaded,
    library: &str,
    shown: &str,
    mistakes: &mut Mistakes,
) -> bool {
    if library.is_empty() || loaded.files.first().is_none_or(|f| f.name != library) {
        return false;
    }
    mistakes.add(
        Pos {
            file: 0,
            line: 1,
            column: 1,
        },
        format!(
            "`{shown}` has the same name as the library it's run with, `{library}`, so \
             `import … from \"{library}\"` couldn't tell them apart. Rename the file, like `main.vr`."
        ),
    );
    true
}

/// Reads the host's library, the file named `name`, if no file imported it already, and
/// every file it imports. Its number, or `None` (with a mistake) when there's no such file.
pub fn load_host_library(
    loaded: &mut Loaded,
    name: &str,
    files: &mut dyn Files,
    mistakes: &mut Mistakes,
) -> Option<usize> {
    let number = match loaded.files.iter().position(|f| f.name == name) {
        Some(found) => found,
        None => {
            let Some((shown, text)) = files.read(name) else {
                mistakes.add(
                    Pos {
                        file: 0,
                        line: 1,
                        column: 1,
                    },
                    format!(
                        "The host's library, {name}.vr, isn't there, so the fields it gives \
                         modules can't be known. This is a mistake in the host, not in your code."
                    ),
                );
                return None;
            };
            let number = loaded.files.len();
            loaded
                .files
                .push(read_file(number, &shown, name, &text, mistakes));
            let mut at = number;
            while at < loaded.files.len() {
                let imports = loaded.files[at].program.imports.clone();
                let mut from = Vec::new();
                for import in &imports {
                    from.push(find_file(at, import, &mut loaded.files, files, mistakes));
                }
                loaded.files[at].from = from;
                at += 1;
            }
            number
        }
    };
    loaded.host_library = Some(number);
    Some(number)
}

fn read_file(
    number: usize,
    shown: &str,
    name: &str,
    text: &str,
    mistakes: &mut Mistakes,
) -> LoadedFile {
    let tokens = crate::lexer::lex_file(text, number, mistakes);
    let mut words = HashSet::new();
    gather_words(&tokens, &mut words);
    let program = crate::parser::parse_file(&tokens, number, mistakes);
    LoadedFile {
        shown: shown.to_string(),
        name: name.to_string(),
        text: text.to_string(),
        program,
        words,
        from: Vec::new(),
    }
}

impl LoadedFile {
    /// Each of its imports, with the number of the file it brings things in from, once found.
    pub fn imports_with_files(&self) -> Vec<(Import, Option<usize>)> {
        self.program
            .imports
            .iter()
            .cloned()
            .zip(self.from.iter().copied().chain(std::iter::repeat(None)))
            .collect()
    }
}

fn gather_words(tokens: &[Token], words: &mut HashSet<String>) {
    for t in tokens {
        match &t.kind {
            Kind::Word(w) => {
                words.insert(w.clone());
            }
            Kind::Template(pieces) => {
                for p in pieces {
                    if let Piece::Value(inner, _) = p {
                        gather_words(inner, words);
                    }
                }
            }
            _ => {}
        }
    }
}

/// The number of the file an import names, reading it if it hasn't been read yet.
fn find_file(
    importer: usize,
    import: &Import,
    loaded: &mut Vec<LoadedFile>,
    files: &mut dyn Files,
    mistakes: &mut Mistakes,
) -> Option<usize> {
    let name = &import.file;
    if let Some(message) = bad_file_name(name) {
        mistakes.add(import.file_pos, message);
        return None;
    }
    if *name == loaded[importer].name {
        mistakes.add(
            import.file_pos,
            "A file can't import from itself: everything in it can already be used here. Take \
             this `import` out.",
        );
        return None;
    }
    if let Some(found) = loaded.iter().position(|f| f.name == *name) {
        return Some(found);
    }
    match files.read(name) {
        Some((shown, text)) => {
            let number = loaded.len();
            let file = read_file(number, &shown, name, &text, mistakes);
            loaded.push(file);
            Some(number)
        }
        None => {
            mistakes.add(
                import.file_pos,
                format!(
                    "There's no file called {name}.vr in {}. Check its name: files are named \
                     from the project folder, without `.vr`, and with their folder in front \
                     when they're in one, like `import Path from \"tools/paths\";`.",
                    files.folder()
                ),
            );
            None
        }
    }
}

/// What's wrong with a file's name in an `import`, if anything.
fn bad_file_name(name: &str) -> Option<String> {
    let example = "like `import Goblin from \"enemies\";` or `import Path from \"tools/paths\";`";
    if name.is_empty() {
        return Some(format!("Name the file to import from, {example}."));
    }
    if let Some(without) = name.strip_suffix(".vr") {
        return Some(format!(
            "A file is named without its `.vr` ending: write \"{without}\"."
        ));
    }
    if name.contains('\\') {
        return Some(format!(
            "Folders in a file's name are split with `/`, on every computer: write \"{}\".",
            name.replace('\\', "/")
        ));
    }
    if name.starts_with('/') || name.contains(':') {
        return Some(format!(
            "A file is named from the project folder, not from the top of the computer, {example}."
        ));
    }
    if name.split('/').any(|part| part == ".." || part == ".") {
        return Some(format!(
            "A file is named from the project folder, so its name can't go up out of it with \
             `..`. Move the file into the project, and name it from there, {example}."
        ));
    }
    if name.split('/').any(str::is_empty) {
        return Some(format!(
            "There's an empty folder name in \"{name}\": folders are split by one `/`, {example}."
        ));
    }
    let good = |c: char| c.is_alphanumeric() || c == '_' || c == '-' || c == ' ' || c == '.';
    if !name.chars().all(|c| good(c) || c == '/') {
        return Some(format!(
            "\"{name}\" has signs a file's name can't have. Use letters, digits, `_` and `-`, \
             and `/` between folders, {example}."
        ));
    }
    None
}

/// What a file makes at its top: each name, what it is, and where.
struct Made {
    what: &'static str,
    pos: Pos,
    exported: bool,
    variable: bool,
}

fn made_in(program: &Program) -> HashMap<String, Made> {
    let exported: HashSet<&str> = program.exports.iter().map(|(n, _)| n.as_str()).collect();
    let mut made = HashMap::new();
    for s in &program.statements {
        let (name, what, pos, variable) = match s {
            Statement::Declare(d) => (&d.name, "a variable", d.name_pos, true),
            Statement::Method(m) => (&m.name, "a method", m.name_pos, false),
            Statement::State(d) => (&d.name, "a state", d.name_pos, false),
            Statement::Module(d) if d.assembly => (&d.name, "an assembly", d.name_pos, false),
            Statement::Module(d) => (&d.name, "a module", d.name_pos, false),
            Statement::Ability(d) => (&d.name, "an ability", d.name_pos, false),
            Statement::Data(d) => (&d.name, "a data block", d.name_pos, false),
            Statement::Event(d) => (&d.name, "an event", d.name_pos, false),
            _ => continue,
        };
        made.entry(name.clone()).or_insert(Made {
            what,
            pos,
            exported: program.export_all.is_some() || exported.contains(name.as_str()),
            variable,
        });
    }
    made
}

/// The files joined into one program, ready to check.
pub struct Joined {
    pub program: Program,
    /// Each file's `end` line, by its number.
    pub end_lines: Vec<usize>,
    /// The files in the order they run: each file's imports before it.
    pub order: Vec<usize>,
    /// Inside names, with the names as written, longest first.
    pub renamed: Vec<(String, String)>,
    /// What each file makes at its top, for pointing out names made in another file.
    pub files: Vec<FileFacts>,
}

/// What pointing out a name made in another file needs to know about a file.
pub struct FileFacts {
    pub shown: String,
    pub name: String,
    made: HashMap<String, Made>,
}

pub fn join(loaded: Loaded, mistakes: &mut Mistakes) -> Joined {
    let mut files = loaded.files;
    let made: Vec<HashMap<String, Made>> = files.iter().map(|f| made_in(&f.program)).collect();

    // Each file's imports: the name as written, and the file it's from.
    let mut imported: Vec<HashMap<String, usize>> = vec![HashMap::new(); files.len()];
    for (number, file) in files.iter().enumerate() {
        let mut lines: HashMap<String, (usize, Pos)> = HashMap::new();
        for (import, from) in file.program.imports.iter().zip(&file.from) {
            let Some(from) = *from else { continue };
            let theirs = &made[from];
            let names: Vec<(String, Pos)> = if import.all {
                let mut all: Vec<(String, Pos)> = theirs
                    .iter()
                    .filter(|(_, m)| m.exported)
                    .map(|(n, _)| (n.clone(), import.pos))
                    .collect();
                all.sort();
                all
            } else {
                import.names.clone()
            };
            for (name, at) in names {
                let other = &files[from];
                match theirs.get(&name) {
                    None => {
                        let hint = theirs
                            .keys()
                            .find(|k| k.eq_ignore_ascii_case(&name))
                            .map(|k| format!(" Capitals matter in names: did you mean `{k}`?"))
                            .unwrap_or_else(|| {
                                " Check its spelling, or make it there with `export` in front."
                                    .to_string()
                            });
                        mistakes.add(
                            at,
                            format!(
                                "{} has nothing called `{name}` to import.{hint}",
                                other.shown
                            ),
                        );
                        continue;
                    }
                    Some(m) if !m.exported => {
                        mistakes.add(
                            at,
                            format!(
                                "`{name}` is {} in {}, but only that file can use it, since it \
                                 isn't exported. Add `export` in front of it there (line {}), \
                                 like {}.",
                                m.what,
                                other.shown,
                                m.pos.line,
                                export_example(m.what, &name)
                            ),
                        );
                        continue;
                    }
                    Some(_) => {}
                }
                if let Some(own) = made[number].get(&name) {
                    mistakes.add(
                        at,
                        format!(
                            "This file already has {} called `{name}` (line {}), so it can't \
                             import another from {}. Give one of them another name.",
                            own.what, own.pos.line, other.shown
                        ),
                    );
                    continue;
                }
                if let Some((first_from, first_at)) = lines.get(&name) {
                    if *first_from != from {
                        mistakes.add(
                            at,
                            format!(
                                "`{name}` is already imported from {} (line {}), so it can't come \
                                 from {} too: a name means one thing. Import it from one file \
                                 only.",
                                files[*first_from].shown, first_at.line, other.shown
                            ),
                        );
                    }
                    continue;
                }
                lines.insert(name.clone(), (from, at));
            }
        }
        imported[number] = lines.into_iter().map(|(n, (f, _))| (n, f)).collect();
    }

    // The order the files run in: each file's imports first, in the order written.
    let mut order = Vec::new();
    let mut seen = vec![false; files.len()];
    fn visit(at: usize, files: &[LoadedFile], seen: &mut [bool], order: &mut Vec<usize>) {
        if seen[at] {
            return;
        }
        seen[at] = true;
        for from in files[at].from.iter().flatten() {
            visit(*from, files, seen, order);
        }
        order.push(at);
    }
    // A host's library runs first, even when nothing imports it.
    if let Some(library) = loaded.host_library {
        visit(library, &files, &mut seen, &mut order);
    }
    visit(0, &files, &mut seen, &mut order);

    // Inside names: a name a file makes is changed when another file uses the same word for
    // something else (anything but importing it from this file).
    let texts: Vec<&str> = files.iter().map(|f| f.text.as_str()).collect();
    let mut inside: Vec<HashMap<String, String>> = vec![HashMap::new(); files.len()];
    let mut taken: HashSet<String> = HashSet::new();
    let mut renamed = Vec::new();
    for (number, mine) in made.iter().enumerate() {
        let mut names: Vec<&String> = mine.keys().collect();
        names.sort();
        for name in names {
            let clashes = files.iter().enumerate().any(|(other, f)| {
                other != number
                    && f.words.contains(name)
                    && imported[other].get(name) != Some(&number)
            });
            if !clashes {
                continue;
            }
            let base = format!("{name}__{}", tidy(&files[number].name));
            let mut candidate = base.clone();
            let mut n = 2;
            while taken.contains(&candidate) || texts.iter().any(|t| t.contains(&candidate)) {
                candidate = format!("{base}{n}");
                n += 1;
            }
            taken.insert(candidate.clone());
            inside[number].insert(name.clone(), candidate.clone());
            renamed.push((candidate, name.clone()));
        }
    }
    renamed.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.0.cmp(&b.0)));

    // What each file's names mean inside: its own, and what it imports.
    let maps: Vec<HashMap<String, String>> = (0..files.len())
        .map(|number| {
            let mut map = inside[number].clone();
            for (name, from) in &imported[number] {
                if let Some(theirs) = inside[*from].get(name) {
                    map.insert(name.clone(), theirs.clone());
                }
            }
            map
        })
        .collect();

    // Each module's members, by its inside name, with those it gets with `like`.
    let mut own_members: HashMap<String, (HashSet<String>, Option<String>)> = HashMap::new();
    for (number, file) in files.iter().enumerate() {
        for s in &file.program.statements {
            if let Statement::Module(d) = s {
                let mut members: HashSet<String> = HashSet::new();
                if let Some(has) = &d.has {
                    members.extend(has.fields.iter().map(|f| f.name.clone()));
                }
                members.extend(d.methods.iter().map(|m| m.name.clone()));
                members.extend(d.events.iter().map(|e| e.name.clone()));
                members.insert("state".to_string());
                members.insert("stateTime".to_string());
                members.insert("stateOrigin".to_string());
                let key = maps[number].get(&d.name).unwrap_or(&d.name).clone();
                let like = d
                    .like
                    .as_ref()
                    .map(|(l, _)| maps[number].get(l).unwrap_or(l).clone());
                own_members.entry(key).or_insert((members, like));
            }
        }
    }
    let mut members: HashMap<String, HashSet<String>> = HashMap::new();
    for key in own_members.keys() {
        let mut all = HashSet::new();
        let mut at = Some(key.clone());
        let mut guard = HashSet::new();
        while let Some(module) = at {
            if !guard.insert(module.clone()) {
                break;
            }
            match own_members.get(&module) {
                Some((m, like)) => {
                    all.extend(m.iter().cloned());
                    at = like.clone();
                }
                None => break,
            }
        }
        members.insert(key.clone(), all);
    }

    for (number, file) in files.iter_mut().enumerate() {
        rename(
            &mut file.program.statements,
            &Names {
                map: &maps[number],
                members: &members,
            },
        );
    }

    // Joined, in the order the files run.
    let mut imported_vars = HashMap::new();
    for (number, names) in imported.iter().enumerate() {
        let vars: Vec<String> = names
            .iter()
            .filter(|(n, from)| made[**from].get(*n).is_some_and(|m| m.variable))
            .map(|(n, _)| maps[number].get(n).unwrap_or(n).clone())
            .collect();
        imported_vars.insert(number, vars);
    }
    let end_lines: Vec<usize> = files.iter().map(|f| f.program.end_line).collect();
    let mut statements = Vec::new();
    let mut parts: Vec<Option<Vec<Statement>>> = files
        .iter_mut()
        .map(|f| Some(std::mem::take(&mut f.program.statements)))
        .collect();
    for &number in &order {
        statements.extend(parts[number].take().unwrap_or_default());
    }
    let facts = files
        .into_iter()
        .zip(made)
        .map(|(f, made)| FileFacts {
            shown: f.shown,
            name: f.name,
            made,
        })
        .collect();
    Joined {
        program: Program {
            statements,
            end_line: end_lines[0],
            imports: Vec::new(),
            exports: Vec::new(),
            export_all: None,
            imported_vars,
            strict_allowed: false,
            strict: false,
            host_fields: Vec::new(),
            host_library: None,
        },
        end_lines,
        order,
        renamed,
        files: facts,
    }
}

/// A file's name made into letters, digits and `_`, for inside names.
fn tidy(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

/// How to write `export` in front of something: `` `export module Goblin { … }` ``.
fn export_example(what: &str, name: &str) -> String {
    match what {
        "a variable" => format!("`export int {name}: …;`, with its own type"),
        "a method" => format!("`export method {name}( … ) {{ … }}`"),
        "a state" => format!("`export state {name} = [ … ];`"),
        "an assembly" => format!("`export assembly {name} {{ … }}`"),
        "a module" => format!("`export module {name} {{ … }}`"),
        "a data block" => format!("`export data {name} {{ … }}`"),
        _ => format!("`export event {name}( … );`"),
    }
}

/// What pointing out names made in other files needs to know about files read but not
/// joined (a program of one file).
pub fn facts_of(files: &[LoadedFile]) -> Vec<FileFacts> {
    files
        .iter()
        .map(|f| FileFacts {
            shown: f.shown.clone(),
            name: f.name.clone(),
            made: made_in(&f.program),
        })
        .collect()
}

/// Shows inside names as written again, in every mistake.
pub fn show_as_written(list: &mut [Mistake], renamed: &[(String, String)]) {
    for m in list {
        m.message = as_written(&m.message, renamed);
    }
}

/// For a name Veer doesn't know that another of the project's files makes: says which file,
/// and how to import it.
pub fn point_to_other_files(
    list: &mut [Mistake],
    joined: &[FileFacts],
    names: &[String],
    files: &mut dyn Files,
) {
    let unknown: Vec<(usize, String)> = list
        .iter()
        .enumerate()
        .filter_map(|(i, m)| unknown_name(&m.message).map(|n| (i, n)))
        .collect();
    if unknown.is_empty() {
        return;
    }
    // The project's other files, read only now that they might help.
    let mut others: Vec<FileFacts> = Vec::new();
    for name in files.others() {
        if joined.iter().any(|f| f.name == name) {
            continue;
        }
        if let Some((shown, text)) = files.read(&name) {
            let mut ignored = Mistakes::default();
            let tokens = crate::lexer::lex(&text, &mut ignored);
            let program = crate::parser::parse(&tokens, &mut ignored);
            others.push(FileFacts {
                shown,
                name,
                made: made_in(&program),
            });
        }
    }
    for (i, name) in unknown {
        let here = list[i].pos.file;
        let here_name = names.get(here).map(String::as_str).unwrap_or_default();
        let found = joined
            .iter()
            .enumerate()
            .filter(|(n, _)| *n != here)
            .map(|(_, f)| f)
            .chain(others.iter())
            .find(|f| f.made.contains_key(&name) && f.shown != here_name);
        let Some(file) = found else { continue };
        let m = &file.made[&name];
        let import = format!("`import {name} from \"{}\";`", file.name);
        list[i].message = if m.exported {
            format!(
                "Veer doesn't know `{name}` in this file. It's {} made in {}: bring it in at the \
                 top of this file with {import}.",
                m.what, file.shown
            )
        } else {
            format!(
                "Veer doesn't know `{name}` in this file. It's {} made in {}, which keeps it to \
                 itself: add `export` in front of it there (line {}), then bring it in at the \
                 top of this file with {import}.",
                m.what, file.shown, m.pos.line
            )
        };
    }
}

/// The name in a mistake saying Veer doesn't know it, if that's what the mistake says.
fn unknown_name(message: &str) -> Option<String> {
    for start in [
        "Veer doesn't know a method called `",
        "Veer doesn't know the type `",
        "Veer doesn't know `",
    ] {
        if let Some(rest) = message.strip_prefix(start) {
            let name = rest.split('`').next()?;
            // A hint about capitals is better left as it is.
            if message.contains("Capitals matter") {
                return None;
            }
            return Some(name.to_string());
        }
    }
    None
}
