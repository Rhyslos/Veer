//! Modules: `module Dog { has { … } method bark() { … } }`, assemblies, and `destroy`.

use super::Parser;
use crate::ast::{
    EventDef, Expr, ExprKind, FieldDef, Has, HintNumber, HintRange, Hints, LinkDef, Method,
    ModuleDef, Reaction, ReactionKind, Statement, Type, TypeParam,
};
use crate::mistake::Pos;
use crate::token::{Kind, Token};
use crate::words::is_reserved;

impl<'t> Parser<'t, '_> {
    /// `single module Game { … }`, with `single` next: a module that's one of a kind.
    pub(super) fn single_module(&mut self, pos: Pos) -> Option<Statement> {
        match self.peek_at(1) {
            Some(t) if t.is_word("module") || t.is_word("assembly") => {
                let assembly = t.is_word("assembly");
                self.at += 1;
                let start = self.peek()?.pos;
                match self.module_def(start, assembly)? {
                    Statement::Module(mut d) => {
                        d.pos = pos;
                        d.single = Some(pos);
                        d.one_of_a_kind = true;
                        Some(Statement::Module(d))
                    }
                    other => Some(other),
                }
            }
            _ => self.fail(
                pos,
                "`single` goes in front of `module`, for a module there's only ever one of, used \
                 by its name: `single module Game { … }`, then `Game.start();`. Take it out here.",
            ),
        }
    }

    /// `private` and `static` in front of a module's field or method, in either order: where
    /// each is written. Each is written once.
    pub(super) fn member_marks(&mut self) -> (Option<Pos>, Option<Pos>) {
        let (mut private, mut is_static) = (None, None);
        while let Some(t) = self.peek() {
            let slot = if t.is_word("private") {
                &mut private
            } else if t.is_word("static") {
                &mut is_static
            } else {
                break;
            };
            let (pos, word) = (
                t.pos,
                if t.is_word("private") {
                    "private"
                } else {
                    "static"
                },
            );
            if slot.is_some() {
                self.mistakes.add(
                    pos,
                    format!("`{word}` is already written here: once is enough. Take this one out."),
                );
            } else {
                *slot = Some(pos);
            }
            self.at += 1;
        }
        (private, is_static)
    }

    /// `module Dog like Pet { has { … } method … }`, or `assembly House { … }`.
    pub(super) fn module_def(&mut self, pos: Pos, assembly: bool) -> Option<Statement> {
        let word = if assembly { "assembly" } else { "module" };
        self.at += 1;
        let (name, name_pos) = self.new_name(word)?;
        let takes = if self.at_sign("(") {
            self.type_params(word, &name)?
        } else {
            Vec::new()
        };
        let mut like_with = Vec::new();
        let like = if self.at_word("like") {
            self.at += 1;
            match self.peek() {
                Some(Token {
                    kind: Kind::Word(w),
                    pos,
                    ..
                }) if !is_reserved(w) => {
                    let found = (w.clone(), *pos);
                    // `like List(T)`: read as a type, for the types given it.
                    match self.type_word("") {
                        Some((crate::ast::Type::Typed(t), _)) => like_with = t.args.clone(),
                        Some(_) => {}
                        None => return None,
                    }
                    Some(found)
                }
                _ => {
                    let at = self.here();
                    return self.fail(
                        at,
                        format!(
                            "After `like`, name the module {name} builds on: \
                             `{word} {name} like Hero {{ … }}`."
                        ),
                    );
                }
            }
        } else {
            None
        };
        let can = if self.at_word("can") {
            self.can_list(&format!("{word} {name}"))?
        } else {
            Vec::new()
        };
        if self.at_word("like") && like.is_none() && !can.is_empty() {
            // `can … like …`: read, and said to be the other way round.
            let at = self.here();
            self.at += 1;
            let parent = match self.peek() {
                Some(Token {
                    kind: Kind::Word(w),
                    ..
                }) if !is_reserved(w) => {
                    self.at += 1;
                    w.clone()
                }
                _ => "Hero".to_string(),
            };
            let abilities: Vec<&str> = can.iter().map(|(n, _)| n.as_str()).collect();
            self.mistakes.add(
                at,
                format!(
                    "`like` comes first, then `can`: `{word} {name} like {parent} can {} {{ … }}`.",
                    abilities.join(", ")
                ),
            );
        }
        let Some(open) = self.peek().filter(|t| t.is_sign("{")).map(|t| t.pos) else {
            let at = self.here();
            if let Some(Kind::Word(w)) = self.peek().map(|t| &t.kind) {
                if w == "implements" || w == "conforms" {
                    let ability = match self.peek_at(1).map(|t| &t.kind) {
                        Some(Kind::Word(b)) if !is_reserved(b) => b.clone(),
                        _ => "Hittable".to_string(),
                    };
                    return self.fail(
                        at,
                        format!(
                            "Veer has no `{w}`: {} {word} that has an ability says so with \
                             `can`: `{word} {name} can {ability} {{ … }}`.",
                            crate::ast::a_or_an(word)
                        ),
                    );
                }
            }
            // `extends Pet`, `: Pet` or `(Pet)`, from other languages.
            let other = match self.peek().map(|t| &t.kind) {
                Some(Kind::Word(w)) if matches!(w.as_str(), "extends" | "inherits") => {
                    Some(format!(
                        "Veer has no `{w}`: {} {word} builds on another with `like`",
                        crate::ast::a_or_an(word)
                    ))
                }
                Some(Kind::Sign(s @ (":" | "("))) => Some(format!(
                    "{} {word} builds on another with `like`, not with `{s}`",
                    if crate::ast::a_or_an(word) == "an" {
                        "An"
                    } else {
                        "A"
                    }
                )),
                _ => None,
            };
            if let Some(start) = other {
                let base = match self.peek_at(1).map(|t| &t.kind) {
                    Some(Kind::Word(b)) if !is_reserved(b) => b.clone(),
                    _ => "Pet".to_string(),
                };
                return self.fail(at, format!("{start}: `{word} {name} like {base} {{ … }}`."));
            }
            return self.fail(
                at,
                format!(
                    "A {word}'s insides go in braces: its fields in `has {{ }}`, then its \
                     methods, as in `{word} {name} {{ has {{ int hp: 10; }} method hit() {{ … }} }}`."
                ),
            );
        };
        self.at += 1;
        let mut has: Option<Has> = None;
        let mut methods: Vec<Method> = Vec::new();
        let mut reactions: Vec<Reaction> = Vec::new();
        let mut events: Vec<EventDef> = Vec::new();
        let mut links: Vec<LinkDef> = Vec::new();
        let mut init: Option<(Pos, crate::ast::Block)> = None;
        let close = loop {
            match self.peek() {
                None => break self.module_unclosed(open),
                Some(t) if t.is_word("end") => break self.module_unclosed(open),
                Some(_) if self.at_free_semicolon() => self.at += 1,
                Some(t) if t.is_sign("}") => {
                    self.at += 1;
                    break t.pos;
                }
                Some(t) if t.is_word("has") => {
                    let at = t.pos;
                    let start = self.at;
                    let found = self.has();
                    if let Some(found) = found {
                        if let Some(first) = &has {
                            self.mistakes.add(
                                at,
                                format!(
                                    "`{name}` already has a `has` (line {}). Put all its fields \
                                     in that one.",
                                    first.pos.line
                                ),
                            );
                        } else if let Some(m) = methods.first() {
                            self.mistakes.add(
                                at,
                                format!(
                                    "A module's `has` comes first, before its methods: move it \
                                     above `method {}` (line {}).",
                                    m.name, m.pos.line
                                ),
                            );
                        } else {
                            has = Some(found);
                        }
                    } else {
                        self.skip_after(start);
                    }
                }
                Some(t)
                    if t.is_word("update")
                        || t.is_word("enter")
                        || t.is_word("exit")
                        || t.is_word("event")
                        || t.is_word("link") =>
                {
                    let start = self.at;
                    let read = if t.is_word("event") {
                        self.event_def().map(|e| events.push(e))
                    } else if t.is_word("link") {
                        self.link(false).map(|l| links.push(l))
                    } else {
                        let kind = match () {
                            _ if t.is_word("update") => ReactionKind::Update,
                            _ if t.is_word("enter") => ReactionKind::Enter,
                            _ => ReactionKind::Exit,
                        };
                        self.reaction(kind).map(|r| reactions.push(r))
                    };
                    if read.is_none() {
                        self.skip_after(start);
                    }
                }
                Some(t) if t.is_word("init") => {
                    let at = t.pos;
                    let start = self.at;
                    self.at += 1;
                    match self.block("`init`'s code goes in braces: `init { … }`.") {
                        Some(body) => {
                            if let Some((first, _)) = &init {
                                self.mistakes.add(
                                    at,
                                    format!(
                                        "`{name}` already has an `init` (line {}). Put all of it \
                                         in that one.",
                                        first.line
                                    ),
                                );
                            } else {
                                init = Some((at, body));
                            }
                        }
                        None => self.skip_after(start),
                    }
                }
                Some(t) if t.is_word("private") || t.is_word("static") => {
                    let start = self.at;
                    let (private, is_static) = self.member_marks();
                    let marked = self.peek().is_some_and(|t| {
                        (t.is_word("method") && !self.method_value_ahead())
                            || (t.is_word("async")
                                && self.peek_at(1).is_some_and(|n| n.is_word("method")))
                    });
                    if !marked {
                        let word = if private.is_some() {
                            "private"
                        } else {
                            "static"
                        };
                        let at = private.or(is_static).unwrap_or(self.here());
                        self.mistakes.add(
                            at,
                            format!(
                                "`{word}` goes in front of one of the module's methods, \
                                 `{word} method …`, or a field in its `has`: \
                                 `has {{ {word} int count: 0; }}`."
                            ),
                        );
                        if self.at == start {
                            self.at += 1;
                        }
                        continue;
                    }
                    if let Some(Statement::Method(mut m)) = self.statement_or_skip() {
                        m.private = private.is_some();
                        m.is_static = is_static.is_some();
                        m.pos = self.tokens[start].pos;
                        methods.push(m);
                    }
                }
                Some(t) if t.is_word("unlink") => {
                    let at = t.pos;
                    let start = self.at;
                    if self.link(true).is_some() {
                        self.mistakes.add(
                            at,
                            "A link written in a module is made for every one of it, so there's \
                             nothing to unlink there. To cut a link, write `unlink` inside one \
                             of its methods: `method quiet() { unlink … : …; }`.",
                        );
                    } else {
                        self.skip_after(start);
                    }
                }
                Some(t) => {
                    let at = t.pos;
                    match self.statement_or_skip() {
                        Some(Statement::Method(m)) => methods.push(m),
                        Some(Statement::Declare(d)) => {
                            self.mistakes.add(
                                d.pos,
                                format!(
                                    "A module's fields go in its `has`: `has {{ {} {}: … }}`.",
                                    d.ty.word(),
                                    d.name
                                ),
                            );
                        }
                        Some(Statement::Module(m)) => {
                            self.mistakes.add(
                                m.pos,
                                format!(
                                    "A module is written at the top of the file, not inside \
                                     another: move `module {} {{ … }}` out to the top.",
                                    m.name
                                ),
                            );
                        }
                        Some(Statement::State(d)) => {
                            self.mistakes.add(
                                d.pos,
                                format!(
                                    "A state is made at the top of the file, not inside a \
                                     module: move `state {} = [ … ];` out to the top. To give \
                                     the module a state of its own, write `state: {}.…;` in \
                                     its `has`.",
                                    d.name, d.name
                                ),
                            );
                        }
                        Some(Statement::Data(d)) => {
                            self.mistakes.add(
                                d.pos,
                                format!(
                                    "A data block is made at the top of the file, not inside a \
                                     module: move `data {} {{ … }}` out to the top. A field can \
                                     still hold one: `has {{ {} x: {{ … }}; }}`.",
                                    d.name, d.name
                                ),
                            );
                        }
                        Some(Statement::Attach(a)) => {
                            self.mistakes.add(
                                a.pos,
                                format!(
                                    "`attach` is written at the top of the file, not inside a \
                                     module: move `attach {}: {} {{ … }}` out to the top.",
                                    a.data, a.state
                                ),
                            );
                        }
                        Some(_) => {
                            self.mistakes.add(
                                at,
                                "Inside a module go its `has { }` and its methods. To run \
                                 this, put it in a method, like `method start() { … }`, and \
                                 call that."
                                    .to_string(),
                            );
                        }
                        // Already pointed out: a word that comes later, like `update`, says so.
                        None => {}
                    }
                }
            }
        };
        Some(Statement::Module(ModuleDef {
            pos,
            assembly,
            name,
            name_pos,
            like,
            can,
            has,
            methods,
            reactions,
            events,
            links,
            init,
            close,
            single: None,
            one_of_a_kind: false,
            takes,
            like_with,
            filled: None,
        }))
    }

    /// `(T, U like Card, V can Hittable)` after a module's name, with the `(` next: the types
    /// it takes.
    fn type_params(&mut self, word: &str, name: &str) -> Option<Vec<TypeParam>> {
        let open = self.next()?.pos;
        let example = format!("`{word} {name}(T) {{ … }}`, or `{word} {name}(T like Card)`");
        let mut takes: Vec<TypeParam> = Vec::new();
        loop {
            let (param, pos) = match self.peek() {
                Some(Token {
                    kind: Kind::Word(w),
                    pos,
                    ..
                }) if !is_reserved(w) && crate::ast::Type::from_word(w).is_none() => {
                    (w.clone(), *pos)
                }
                _ => {
                    let at = self.here();
                    return self.fail(
                        at,
                        format!(
                            "A module that takes a type names it in the brackets, with a name of \
                             its own that stands for whichever type is given: {example}."
                        ),
                    );
                }
            };
            self.at += 1;
            if takes.iter().any(|t| t.name == param) {
                self.mistakes.add(
                    pos,
                    format!("`{param}` is named twice in these brackets: give each type its own name, like `{name}(K, V)`."),
                );
            }
            let mut limit = None;
            let mut can = false;
            if self.at_word("like") || self.at_word("can") {
                can = self.at_word("can");
                self.at += 1;
                match self.peek() {
                    Some(Token {
                        kind: Kind::Word(w),
                        pos,
                        ..
                    }) if !is_reserved(w) => {
                        limit = Some((w.clone(), *pos));
                        self.at += 1;
                    }
                    _ => {
                        let at = self.here();
                        let what = if can { "an ability" } else { "a module" };
                        return self.fail(
                            at,
                            format!(
                                "Name {what} after `{}`: {example}.",
                                if can { "can" } else { "like" }
                            ),
                        );
                    }
                }
            }
            takes.push(TypeParam {
                name: param,
                pos,
                limit,
                can,
            });
            if self.eat_sign(",") {
                continue;
            }
            if self.eat_sign(")") {
                return Some(takes);
            }
            let at = self.here();
            return self.fail(
                at,
                format!(
                    "The `(` on line {} isn't closed: name the types it takes, split by `,`, then \
                     `)`, as in {example}.",
                    open.line
                ),
            );
        }
    }

    fn module_unclosed(&mut self, open: Pos) -> Pos {
        self.mistakes.add_always(
            open,
            format!(
                "The `{{` on line {} isn't closed: the module needs a `}}` after its last method.",
                open.line
            ),
        );
        self.after_last()
    }

    /// After a mistake that may not have moved on: skips the rest of the statement, as
    /// [`Parser::statement_or_skip`] does.
    fn skip_after(&mut self, start: usize) {
        if !std::mem::take(&mut self.resynced) {
            if self.at == start {
                self.at += 1;
            }
            self.skip_statement();
        }
    }

    /// `has { int hp: 10; Door front; state: DoorState.Locked; }`, with `has` next.
    pub(super) fn has(&mut self) -> Option<Has> {
        let pos = self.next()?.pos;
        let Some(open) = self.peek().filter(|t| t.is_sign("{")).map(|t| t.pos) else {
            let at = self.here();
            return self.fail(
                at,
                "`has` is followed by the module's fields in braces: `has { int hp: 10; }`.",
            );
        };
        self.at += 1;
        let mut fields: Vec<FieldDef> = Vec::new();
        let mut state: Option<(Pos, crate::ast::Expr)> = None;
        // The `group "…";` heading the next fields go under, and how many fields came before
        // it, to find a heading with no field after it.
        let mut group: Option<(String, Pos, usize)> = None;
        let close = loop {
            match self.peek() {
                None => break self.module_unclosed(open),
                Some(t) if t.is_word("end") => break self.module_unclosed(open),
                Some(_) if self.at_free_semicolon() => self.at += 1,
                Some(t) if t.is_sign("}") => {
                    self.at += 1;
                    break t.pos;
                }
                Some(t)
                    if t.is_word("group")
                        && self.peek_at(1).is_some_and(|n| {
                            matches!(n.kind, Kind::Text(_) | Kind::Template(_))
                        }) =>
                {
                    let at = t.pos;
                    let start = self.at;
                    match self.group_heading() {
                        Some(name) => {
                            self.empty_group(&group, fields.len());
                            group = Some((name, at, fields.len()));
                        }
                        None => self.skip_after(start),
                    }
                }
                Some(t)
                    if t.is_word("state") && self.peek_at(1).is_some_and(|n| n.is_sign(":")) =>
                {
                    let at = t.pos;
                    let start = self.at;
                    self.at += 2;
                    let value = self.expr().and_then(|v| self.semicolon().map(|_| v));
                    match value {
                        Some(value) => match &state {
                            Some((first, _)) => self.mistakes.add(
                                at,
                                format!(
                                    "This module already has its state (line {}). A module has \
                                     one state of its own: take out one of the two.",
                                    first.line
                                ),
                            ),
                            None => state = Some((at, value)),
                        },
                        None => self.skip_after(start),
                    }
                }
                Some(t) if t.is_word("method") && !self.method_value_ahead() => {
                    let at = t.pos;
                    self.at += 1;
                    self.mistakes.add(
                        at,
                        "A module's methods go after its `has { }`, not inside it.",
                    );
                    self.skip_statement();
                }
                Some(t) => {
                    let at = t.pos;
                    let start = self.at;
                    match self.field(at) {
                        Some(mut field) => {
                            field.group = group.as_ref().map(|(name, at, _)| (name.clone(), *at));
                            fields.push(field);
                        }
                        None => self.skip_after(start),
                    }
                }
            }
        };
        self.empty_group(&group, fields.len());
        Some(Has {
            pos,
            fields,
            state,
            close,
        })
    }

    /// `group "Movement";`, with `group` next: the heading's name.
    fn group_heading(&mut self) -> Option<String> {
        self.at += 1;
        let t = self.next()?;
        let name = match &t.kind {
            Kind::Text(name) if name.trim().is_empty() => {
                return self.fail(
                    t.pos,
                    "A group's heading names what the fields after it are for, so it can't be \
                     empty: `group \"Movement\";`.",
                );
            }
            Kind::Text(name) => name.clone(),
            _ => {
                return self.fail(
                    t.pos,
                    "A group's heading is plain text, shown as it is, so it can't have values in \
                     it: write it out, like `group \"Movement\";`.",
                );
            }
        };
        self.semicolon()?;
        Some(name)
    }

    /// A `group` heading with no field after it, before the next heading or the end of `has`.
    fn empty_group(&mut self, group: &Option<(String, Pos, usize)>, fields: usize) {
        if let Some((name, at, before)) = group {
            if *before == fields {
                self.mistakes.add(
                    *at,
                    format!(
                        "The group \"{name}\" has no fields after it, so there's nothing for its \
                         heading to go over. Put its fields after it, or take it out."
                    ),
                );
            }
        }
    }

    /// With a field's `:` read: where the hints for a Properties panel start, if its value is
    /// followed by them: `5 (0..10, "How fast it walks");`. They're in brackets at the end, just
    /// before the `;`, holding a range of plain numbers, a tip, or a range then a tip. A range
    /// can't be given to a call, so brackets holding one are always hints; brackets holding only
    /// a tip are a call when they follow a name or a `)` or `]` straight away (`greet("Ada")`).
    fn hints_ahead(&self) -> Option<usize> {
        let mut depth = 0usize;
        let mut i = self.at;
        let semicolon = loop {
            let t = self.tokens.get(i)?;
            match &t.kind {
                Kind::Sign("(" | "[" | "{") => depth += 1,
                Kind::Sign(")" | "]" | "}") if depth == 0 => return None,
                Kind::Sign(")" | "]" | "}") => depth -= 1,
                Kind::Sign(";") if depth == 0 => break i,
                Kind::Word(w) if w == "end" => return None,
                _ => {}
            }
            i += 1;
        };
        let close = semicolon.checked_sub(1)?;
        if !self.tokens.get(close)?.is_sign(")") {
            return None;
        }
        // The `(` matching that `)`.
        let mut depth = 0usize;
        let mut open = close;
        loop {
            let t = &self.tokens[open];
            if t.is_sign(")") {
                depth += 1;
            } else if t.is_sign("(") {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            if open <= self.at {
                return None;
            }
            open -= 1;
        }
        if open <= self.at {
            return None;
        }
        let inside = &self.tokens[open + 1..close];
        let number_end = |at: usize| -> Option<usize> {
            let at = if inside.get(at)?.is_sign("-") {
                at + 1
            } else {
                at
            };
            matches!(inside.get(at)?.kind, Kind::Int(_) | Kind::Float(_)).then_some(at + 1)
        };
        let text_at = |at: usize| {
            inside.len() == at + 1 && matches!(inside[at].kind, Kind::Text(_) | Kind::Template(_))
        };
        let ranged = number_end(0)
            .filter(|&j| inside.get(j).is_some_and(|t| t.is_sign("..")))
            .and_then(|j| number_end(j + 1));
        let fits = match ranged {
            Some(j) if j == inside.len() => true,
            Some(j) => inside[j].is_sign(",") && text_at(j + 1),
            None => text_at(0),
        };
        if !fits {
            return None;
        }
        if ranged.is_none() {
            // Brackets holding only text straight after a name, `)` or `]` are a call.
            let before = &self.tokens[open - 1];
            let touching = before.last.line == self.tokens[open].pos.line
                && before.last.column + 1 == self.tokens[open].pos.column;
            let callable = match &before.kind {
                Kind::Word(w) => !matches!(w.as_str(), "true" | "false" | "nothing"),
                Kind::Sign(")" | "]") => true,
                _ => false,
            };
            if callable && touching {
                return None;
            }
        }
        Some(open)
    }

    /// The hints in brackets, with the `(` next (found by [`Parser::hints_ahead`]).
    fn hints(&mut self) -> Option<Hints> {
        let open = self.next()?.pos;
        let mut hints = Hints {
            pos: Some(open),
            ..Hints::default()
        };
        if !matches!(
            self.peek().map(|t| &t.kind),
            Some(Kind::Text(_) | Kind::Template(_))
        ) {
            let low = self.hint_number()?;
            let at = self.next()?.pos;
            let high = self.hint_number()?;
            hints.range = Some(HintRange {
                pos: low.pos.min(at),
                low,
                high,
            });
            self.eat_sign(",");
        }
        if let Some(t) = self.peek() {
            match &t.kind {
                Kind::Text(tip) => hints.tip = Some((tip.clone(), t.pos, false)),
                Kind::Template(_) => hints.tip = Some((String::new(), t.pos, true)),
                _ => {}
            }
            if hints.tip.is_some() {
                self.at += 1;
            }
        }
        // hints_ahead() found the `)`.
        self.at += 1;
        Some(hints)
    }

    /// One end of a hint's range: a plain number, with `-` in front for one below 0.
    fn hint_number(&mut self) -> Option<HintNumber> {
        let first = self.next()?;
        let pos = first.pos;
        let minus = first.is_sign("-");
        let t = if minus { self.next()? } else { first };
        let (text, value, whole) = match &t.kind {
            Kind::Int(digits) => {
                let digits = digits.replace('_', "");
                let value = digits.parse().unwrap_or(f64::INFINITY);
                (digits, value, true)
            }
            Kind::Float(x) => (
                crate::ast::shown(&Expr::new(ExprKind::Float(*x), pos)),
                *x,
                false,
            ),
            _ => {
                let at = t.pos;
                return self.fail(
                    at,
                    "A range's ends are plain numbers, like `(0..10)`, with `-` in front for one \
                     below 0.",
                );
            }
        };
        Some(if minus {
            HintNumber {
                pos,
                text: format!("-{text}"),
                value: -value,
                whole,
            }
        } else {
            HintNumber {
                pos,
                text,
                value,
                whole,
            }
        })
    }

    /// One field: `int hp: 10;`, `lock int most: 99;`, `private static int count: 0;`, or
    /// `Door front;` with no value.
    fn field(&mut self, pos: Pos) -> Option<FieldDef> {
        let (mut private, mut is_static) = self.member_marks();
        let lock = self.at_word("lock");
        if lock {
            self.at += 1;
            // `lock private int …` is as clear as `private lock int …`.
            let (p, s) = self.member_marks();
            private = private.or(p);
            is_static = is_static.or(s);
        }
        if self.at_word("state") && self.peek_at(1).is_some_and(|n| n.is_sign(":")) {
            let at = private.or(is_static).unwrap_or(pos);
            return self.fail(
                at,
                "A module's own state is read by anyone and changed only by its own methods, \
                 one for each module made, so nothing goes in front of it: `state: Mood.Calm;`.",
            );
        }
        // `cost: 7;`, with no type: a field the module it's built on has, given a new starting
        // value (decision 176). The checker finds its type.
        let short = match self.peek() {
            Some(Token {
                kind: Kind::Word(w),
                pos,
                ..
            }) if !is_reserved(w) && self.peek_at(1).is_some_and(|t| t.is_sign(":")) => {
                Some((w.clone(), *pos))
            }
            _ => None,
        };
        let (ty, ty_pos, name, name_pos) = match short.clone() {
            Some((name, name_pos)) => {
                self.at += 1;
                (Type::Unknown, name_pos, name, name_pos)
            }
            None => {
                let (ty, ty_pos) = self.type_word(
                    "Each field in `has` starts with its type, then its name and value: \
                     `int hp: 10;`.",
                )?;
                let (name, name_pos) = self.new_name(&ty.word())?;
                (ty, ty_pos, name, name_pos)
            }
        };
        // How the field is written, for messages: `int hp`, or `cost` on its own.
        let written = if short.is_some() {
            name.clone()
        } else {
            format!("{} {name}", ty.word())
        };
        let mut hints = Hints::default();
        let value = match self.peek() {
            Some(t) if t.is_sign(":") => {
                self.at += 1;
                match self.hints_ahead() {
                    Some(open) => {
                        // The value is read on its own, up to the hints' `(`.
                        let all = self.tokens;
                        self.tokens = &all[..open];
                        let value = self.expr();
                        self.tokens = all;
                        let value = value?;
                        if self.at != open {
                            // A line ending without its `;`: the brackets found were the
                            // next line's.
                            let after = self.after_last();
                            if self.peek().is_some_and(|t| t.pos.line > after.line) {
                                return self.fail(
                                    after,
                                    "A `;` is missing at the end of this field. Every field \
                                     ends with `;`: `int hp: 10;`.",
                                );
                            }
                            // Something between the value and its hints: point at it.
                            let at = self.here();
                            return self.fail(
                                at,
                                format!(
                                    "A field's hints go in brackets straight after its value: \
                                     `{written}: … (0..10, \"…\");`. Take out what's between \
                                     them."
                                ),
                            );
                        }
                        hints = self.hints()?;
                        Some(value)
                    }
                    None => Some(self.expr()?),
                }
            }
            Some(t) if t.is_sign(";") => None,
            Some(t) if t.is_sign("=") => {
                return self.fail(
                    t.pos,
                    format!(
                        "Values are set with `:`, not `=`: `{} {name}: …;`.",
                        ty.word()
                    ),
                );
            }
            Some(t) if t.is_sign("(") => {
                return self.fail(
                    t.pos,
                    format!(
                        "A module's methods go after its `has {{ }}`, written with `method` in \
                         front: `method {name}( … ) {{ … }}`."
                    ),
                );
            }
            _ => {
                let at = self.here();
                return self.fail(
                    at,
                    format!(
                        "A field is written with its type, its name and a value: `{} {name}: …;`.",
                        ty.word()
                    ),
                );
            }
        };
        self.semicolon()?;
        Some(FieldDef {
            pos,
            lock,
            private: private.is_some(),
            is_static: is_static.is_some(),
            ty,
            ty_pos,
            name,
            name_pos,
            value,
            hints,
            group: None,
            short: short.is_some(),
            kept_hints: None,
        })
    }

    /// `destroy goblin;`
    pub(super) fn destroy(&mut self, pos: Pos) -> Option<Statement> {
        self.at += 1;
        if self.at_sign(";") {
            let at = self.here();
            return self.fail(
                at,
                "`destroy` names the module to remove: `destroy goblin;`.",
            );
        }
        let value = self.expr()?;
        self.semicolon()?;
        Some(Statement::Destroy { pos, value })
    }
}
