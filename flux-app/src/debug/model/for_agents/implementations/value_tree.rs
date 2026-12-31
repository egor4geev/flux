use std::fmt::Write as _;

use flux_dap::Variable;

use crate::debug::model::for_agents::{PendingValue, ValueParts, ValueTree};

impl ValueTree {
    /// Written until there are `enough` bytes.
    pub(crate) fn new(enough: usize) -> Self {
        Self {
            text: String::new(),
            enough,
            pending: Vec::new(),
            internal: 0,
        }
    }

    /// A line of its own: a scope.
    pub(crate) fn line(&mut self, words: &str) {
        self.text.push_str(words);
        self.text.push('\n');
    }

    /// Writes `variable` down, then its parts, `levels` deep. `parent` — the name it is in.
    pub(crate) fn write(&mut self, variable: Variable, parent: &str, levels: usize) {
        self.pending.push(PendingValue::Write {
            variable,
            parent: parent.into(),
            levels,
        });
    }

    /// The parts of a value, before what is still to be written.
    pub(crate) fn open(&mut self, parts: ValueParts) {
        self.pending.push(PendingValue::Read(parts));
    }

    /// Writes down what is known; what to ask the debugger for next. None — everything is written,
    /// or enough.
    pub(crate) fn next(&mut self) -> Option<ValueParts> {
        while !self.is_full() {
            match self.pending.pop()? {
                PendingValue::Read(parts) => return Some(parts),
                PendingValue::Write {
                    variable,
                    parent,
                    levels,
                } => self.write_down(&variable, &parent, levels),
            }
        }
        None
    }

    /// The debugger's answer to what [`next`](Self::next) asked for.
    pub(crate) fn take(&mut self, parts: &ValueParts, variables: Vec<Variable>) {
        let after = parts.after(variables.len());
        self.pending.extend(after.map(PendingValue::Read));
        let all = variables.len();
        let own = variables.into_iter().filter(|variable| !variable.internal);
        let own: Vec<PendingValue> = own
            .map(|variable| PendingValue::Write {
                variable,
                parent: parts.name.clone(),
                levels: parts.levels.saturating_sub(1),
            })
            .collect();
        self.internal += all - own.len();
        self.pending.extend(own.into_iter().rev());
    }

    pub(crate) fn is_full(&self) -> bool {
        self.text.len() >= self.enough
    }

    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    /// How many methods, prototypes and the like aren't in the text.
    pub(crate) fn internal(&self) -> usize {
        self.internal
    }

    /// `name: type = value`. A getter would run code of the program: it is only named.
    fn write_down(&mut self, variable: &Variable, parent: &str, levels: usize) {
        let name = whole_name(parent, &variable.name);
        self.text.push_str(&name);
        if variable.lazy {
            return self.line(" = [a getter: not read, reading it runs code]");
        }
        if let Some(kind) = &variable.type_name {
            let _ = write!(self.text, ": {kind}");
        }
        let _ = writeln!(self.text, " = {}", variable.value.replace('\n', "\\n"));
        if let Some(of) = variable.children.filter(|_| levels > 0) {
            self.open(ValueParts {
                of,
                indexed: variable.indexed,
                from: 0,
                name,
                levels,
            });
        }
    }
}

/// `user.name`, `list[0]`; a name with a dot in it is told from two names: `headers["content.type"]`.
fn whole_name(parent: &str, name: &str) -> String {
    match name {
        _ if parent.is_empty() => name.into(),
        _ if name.starts_with('[') => format!("{parent}{name}"),
        _ if name.bytes().all(|byte| byte.is_ascii_digit()) => format!("{parent}[{name}]"),
        _ if name.contains('.') => format!("{parent}[{name:?}]"),
        _ => format!("{parent}.{name}"),
    }
}

#[cfg(test)]
mod tests {
    use flux_dap::{DebugCommand, VariablesRef};

    use super::*;

    fn variable(name: &str, children: Option<u64>) -> Variable {
        Variable {
            name: name.into(),
            value: "it".into(),
            type_name: None,
            children: children.map(VariablesRef),
            indexed: None,
            expression: None,
            lazy: false,
            internal: false,
        }
    }

    fn parts(of: u64, indexed: Option<usize>, levels: usize) -> ValueParts {
        ValueParts {
            of: VariablesRef(of),
            indexed,
            from: 0,
            name: String::new(),
            levels,
        }
    }

    #[test]
    fn parts_follow_their_value_and_a_cycle_ends_with_the_depth() {
        let mut tree = ValueTree::new(10_000);
        tree.open(parts(1, None, 3));
        // `me` leads back to the same object, as often as it is opened.
        while let Some(asked) = tree.next() {
            assert_eq!(asked.of, VariablesRef(1));
            tree.take(&asked, vec![variable("me", Some(1)), variable("age", None)]);
        }
        assert_eq!(
            tree.text(),
            "me = it\nme.me = it\nme.me.me = it\nme.me.age = it\nme.age = it\nage = it\n"
        );
    }

    #[test]
    fn a_long_list_is_read_by_pages_while_there_is_room() {
        let mut tree = ValueTree::new(2_000);
        tree.open(parts(1, Some(10_000), 1));
        let mut asked = Vec::new();
        while let Some(page) = tree.next() {
            let DebugCommand::Variables {
                page: Some((from, count)),
                ..
            } = page.command()
            else {
                panic!("a long list is asked for whole");
            };
            asked.push(from);
            let elements = from..from + count;
            let elements = elements.map(|at| variable(&at.to_string(), None));
            tree.take(&page, elements.collect());
        }
        assert_eq!(asked, [0, 100, 200]);
        assert!(tree.is_full() && tree.text().len() < 2_100);
        assert!(tree.text().contains("\n199 = it\n200 = it\n"));
        assert_eq!(parts(1, Some(10_000), 1).page_with("[4321]").from, 4_300);
        assert_eq!(parts(1, Some(10_000), 1).page_with("length").from, 0);
        assert_eq!(parts(1, Some(50), 1).page_with("7").from, 0);
    }

    #[test]
    fn getters_are_named_and_internals_only_counted() {
        let mut tree = ValueTree::new(1_000);
        let getter = Variable {
            value: "secret".into(),
            lazy: true,
            ..variable("total", Some(9))
        };
        let prototype = Variable {
            internal: true,
            ..variable("[[Prototype]]", Some(3))
        };
        tree.open(parts(1, None, 3));
        let asked = tree.next().unwrap();
        tree.take(&asked, vec![getter, prototype]);
        assert_eq!(tree.next(), None);
        assert!(tree.text().starts_with("total = [a getter"));
        assert!(!tree.text().contains("secret"));
        assert_eq!(tree.internal(), 1);
    }

    #[test]
    fn names_are_told_apart() {
        assert_eq!(whole_name("", "a.b"), "a.b");
        assert_eq!(whole_name("list", "[0]"), "list[0]");
        assert_eq!(whole_name("list", "0"), "list[0]");
        assert_eq!(whole_name("headers", "a.b"), "headers[\"a.b\"]");
    }
}
