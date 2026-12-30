use std::collections::HashSet;

use crate::RunKind;
use crate::model::manifests::MakeRule;

/// The names `make` looks for.
pub(in crate::model) const MAKEFILES: &[&str] = &["GNUmakefile", "Makefile", "makefile"];

/// Lines that begin with these are for `make` itself.
const NO_RULES: &[&str] = &[
    "ifeq", "ifneq", "ifdef", "ifndef", "else", "include", "-include", "export", "vpath",
];

/// The targets a person may ask for: not patterns, not `.PHONY` and its like, not those named by a
/// variable. One that has several rules is where the first of them is.
pub(in crate::model) fn make_rules(text: &str) -> Vec<MakeRule> {
    let mut rules: Vec<MakeRule> = Vec::new();
    let mut known: HashSet<String> = HashSet::new();
    // The rules of the line above, whose commands may follow, and the last line of these.
    let mut open = 0;
    let mut commands_end = 0;
    let mut in_define = false;
    let mut lines = text.split('\n').enumerate();
    while let Some((number, line)) = lines.next() {
        let mut line = line.trim_end_matches('\r').to_string();
        let mut last = number;
        while line.ends_with('\\') {
            line.pop();
            let Some((next, more)) = lines.next() else {
                break;
            };
            line.push(' ');
            line.push_str(more.trim_end_matches('\r'));
            last = next;
        }
        let word = line.split_whitespace().next().unwrap_or_default();
        if in_define || word == "define" {
            in_define = word != "endef";
            continue;
        }
        if line.starts_with('\t') {
            commands_end = last;
            continue;
        }
        let code = line.split('#').next().unwrap_or_default();
        if code.trim().is_empty() {
            continue;
        }
        end_rules(&mut rules[open..], commands_end);
        open = rules.len();
        if let Some((names, needs)) = rule(code) {
            for name in names.split_whitespace().filter(|name| is_plain(name)) {
                if known.insert(name.to_string()) {
                    rules.push(MakeRule {
                        name: name.to_string(),
                        line: number,
                        end: last,
                        needs: needs.split_whitespace().map(String::from).collect(),
                    });
                }
            }
        }
    }
    end_rules(&mut rules[open..], commands_end);
    rules
}

fn end_rules(rules: &mut [MakeRule], commands_end: usize) {
    for rule in rules {
        rule.end = rule.end.max(commands_end);
    }
}

/// The two sides of `names: needs`; none of an assignment, `NAME := value` or `name: NAME = value`.
fn rule(code: &str) -> Option<(&str, &str)> {
    let (names, needs) = code.split_once(':')?;
    let word = names.split_whitespace().next()?;
    // `$(info a: b)`, `ifeq ($(A),b:c)`.
    let cut = names.matches('(').count() != names.matches(')').count();
    if names.contains('=') || cut || NO_RULES.contains(&word) {
        return None;
    }
    let needs = needs.strip_prefix(':').unwrap_or(needs);
    // What follows `;` is the first command.
    let needs = needs.split(';').next().unwrap_or_default();
    (!is_assignment(needs)).then_some((names, needs))
}

/// `NAME = value`; not `$(SRC:.c=.o)`, whose sign is inside of the brackets.
fn is_assignment(needs: &str) -> bool {
    let mut open = 0;
    needs.chars().any(|char| {
        match char {
            '(' | '{' => open += 1,
            ')' | '}' => open -= 1,
            _ => {}
        }
        char == '=' && open == 0
    })
}

fn is_plain(name: &str) -> bool {
    name.starts_with(|first: char| first.is_ascii_alphanumeric() || first == '_')
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-./+".contains(&byte))
}

/// The target is a command, not a file `make` writes: `.PHONY` names it.
pub(in crate::model) fn is_phony(text: &str, target: &str) -> bool {
    text.lines()
        .filter_map(|line| line.strip_prefix(".PHONY")?.trim_start().strip_prefix(':'))
        .any(|names| names.split_whitespace().any(|name| name == target))
}

pub(in crate::model) fn make_kind(target: &str) -> RunKind {
    match target {
        "run" | "dev" | "start" => RunKind::App,
        "test" | "check" => RunKind::Test,
        _ => RunKind::Script,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn targets_with_their_commands() {
        let text = "CC := cc\nFLAGS ?= a:b\n.PHONY: run test\n%.o: %.c\n\tcc $<\n\nrun: app # go\n\t./app\n\n\techo b:\n\
                    app lib/x.a: main.c \\\n  util.c\n\tcc -o app\nrun: again\nrun: FLAGS = x\n$(OUT): y\n\
                    define TEXT\nfoo: bar\nendef\nclean::\n\trm -f \\\n\t\tapp\nif:=1\n$(info go: b)\nifeq (a:b,c)\nlast: ; true";
        let rules = make_rules(text);
        let seen: Vec<_> = rules
            .iter()
            .map(|rule| (rule.name.as_str(), rule.line, rule.end))
            .collect();
        assert_eq!(
            seen,
            [
                ("run", 6, 9),
                ("app", 10, 12),
                ("lib/x.a", 10, 12),
                ("clean", 19, 21),
                ("last", 25, 25)
            ]
        );
        assert_eq!(rules[1].needs, ["main.c", "util.c"]);
        let objects = make_rules("app: $(SRC:.c=.o) x\n\tcc\n");
        assert_eq!((objects[0].end, objects[0].needs.len()), (1, 2));
        assert!(make_rules("run: \\").iter().any(|rule| rule.name == "run"));
    }
}
