//! Writing statements, blocks and methods as Luau.

use super::Writer;
use crate::ast::{shown, Block, Declare, LoopKind, Method, Statement};

impl Writer {
    /// A method at the top of the file: it ends the piece of top-level code before it, and
    /// starts a new one after it.
    pub(super) fn method(&mut self, m: &Method) {
        let params: Vec<String> = m.params.iter().map(|p| format!("v_{}", p.name)).collect();
        let head = format!(
            "end; {} = function({})",
            self.name(&m.name),
            params.join(", ")
        );
        self.put(m.pos.line, &head);
        self.depth += 1;
        self.statements(&m.body.statements);
        self.depth -= 1;
        self.put(m.body.close.line, "end; P[#P + 1] = function()");
    }

    fn statements(&mut self, statements: &[Statement]) {
        for statement in statements {
            self.statement(statement);
        }
    }

    fn block(&mut self, block: &Block) {
        self.depth += 1;
        self.statements(&block.statements);
        self.depth -= 1;
    }

    pub(super) fn statement(&mut self, statement: &Statement) {
        let line = statement.pos().line;
        match statement {
            Statement::Print { values, .. } => {
                let texts: Vec<String> = values.iter().map(|v| self.text_of(v)).collect();
                self.put(line, &format!("V.print({});", texts.join(", ")));
            }
            Statement::Declare(d) => {
                let text = self.declare(d);
                self.put(line, &text);
            }
            Statement::Set { .. } | Statement::Call(_) => {
                let text = self.change(statement);
                self.put(line, &text);
            }
            Statement::Question {
                asks, otherwise, ..
            } => {
                let mut close = line;
                for (i, (question, block)) in asks.iter().enumerate() {
                    let q = self.yes_or_no(question);
                    let word = if i == 0 { "if" } else { "elseif" };
                    self.put(question.pos.line, &format!("{word} {q} then"));
                    self.block(block);
                    close = block.close.line;
                }
                if let Some(block) = otherwise {
                    self.put(close, "else");
                    self.block(block);
                    close = block.close.line;
                }
                self.put(close, "end;");
            }
            Statement::Loop { kind, body, .. } => self.repeat(line, kind, body),
            Statement::Stop(_) => self.put(line, "do break end;"),
            Statement::Skip(_) => self.put(line, "do continue end;"),
            Statement::Return { value, .. } => {
                let text = match value {
                    Some(v) => format!("do return {} end;", self.value(v)),
                    None => "do return end;".to_string(),
                };
                self.put(line, &text);
            }
            // Methods are only at the top of a file, written by `method` above.
            Statement::Method(_) => {}
        }
    }

    /// `int lives: 3;`: a new local, or a top name given its value.
    fn declare(&mut self, d: &Declare) -> String {
        let value = self.value(&d.value);
        if self.depth == 0 {
            format!("{} = {value};", self.name(&d.name))
        } else {
            format!("local v_{} = {value};", d.name)
        }
    }

    /// A statement that changes something: setting a variable, or calling a method.
    fn change(&mut self, statement: &Statement) -> String {
        match statement {
            Statement::Set { name, value, .. } => {
                format!("{} = {};", self.name(name), self.value(value))
            }
            Statement::Call(call) => format!("{};", self.value(call)),
            _ => unreachable!("change() is only given changes"),
        }
    }

    fn repeat(&mut self, line: usize, kind: &LoopKind, body: &Block) {
        let close = body.close.line;
        match kind {
            LoopKind::Forever => {
                self.put(line, "while true do");
                self.block(body);
                self.put(close, "end;");
            }
            LoopKind::Times(times) => {
                let message = format!(
                    "{} is nothing, so the loop can't count to it.",
                    shown(times)
                );
                let n = self.checked(times, &message);
                self.put(line, &format!("for _ = 1, {n} do"));
                self.block(body);
                self.put(close, "end;");
            }
            LoopKind::While(question) => {
                let q = self.yes_or_no(question);
                self.put(line, &format!("while {q} do"));
                self.block(body);
                self.put(close, "end;");
            }
            LoopKind::Count {
                start,
                keep_going,
                change,
            } => {
                // The change runs at the start of every round but the first, so `skip` (which
                // jumps to the next round) still changes the counter.
                let first = self.hidden("first");
                self.depth += 1;
                let start = self.declare(start);
                let q = self.yes_or_no(keep_going);
                let change = self.change(change);
                self.put(
                    line,
                    &format!(
                        "do {start} local {first} = true; while true do if not {first} then \
                         {change} end; {first} = false; if not {q} then break end;"
                    ),
                );
                self.block(body);
                self.depth -= 1;
                self.put(close, "end; end;");
            }
            LoopKind::Range { name, range, .. } => {
                let (from, to, by) = self.range_parts(range);
                let by = by.map_or(String::new(), |b| format!(", {b}"));
                self.put(line, &format!("for v_{name} = {from}, {to}{by} do"));
                self.block(body);
                self.put(close, "end;");
            }
        }
    }
}
