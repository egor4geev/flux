//! JavaScript and TypeScript: `describe`, `it`, `test` of `node --test`, vitest and jest.

use std::path::Path;

use super::marking::{escape_pattern, from_folder, marks};
use super::node_tests::program;
use crate::api::{FileTargets, RunLanguage, TargetKind, TestRunner, fixed_parts};
use crate::model::manifests::in_library;
use crate::model::source::{Source, Syntax, unquote};
use crate::model::targets::{Command, Found, NodeTests};

pub(super) const EXTENSIONS: &[&str] = &["js", "jsx", "ts", "tsx", "mjs", "cjs", "mts", "cts"];

/// What a file takes the functions in from.
const RUNNERS: &[(&str, TestRunner)] = &[
    ("node:test", TestRunner::Node),
    ("vitest", TestRunner::Vitest),
    ("@jest/globals", TestRunner::Jest),
];

/// The same functions of runners Flux doesn't know.
const OTHER_RUNNERS: &[&str] = &["@playwright/test", "bun:test", "mocha", "cypress"];

const GROUPS: &[&str] = &["describe", "suite", "fdescribe", "xdescribe"];
const TESTS: &[&str] = &["it", "test", "fit", "xit", "xtest"];

/// `it.only(…)`: the name comes after these as well.
const PLAIN: &[&str] = &[
    "only",
    "skip",
    "concurrent",
    "sequential",
    "shuffle",
    "fails",
    "failing",
];
/// `it.each(…)(…)`: these are called before the name.
const CALLED: &[&str] = &["each", "for", "skipIf", "runIf"];

/// A name that isn't written out is shown by its code, if that is short.
const MAX_CODE: usize = 80;

pub(super) fn targets(root: &Path, path: &Path, file: &str, text: &str) -> Option<FileTargets> {
    if in_library(file) {
        return None;
    }
    let is_test_file = is_test_file(file);
    if !is_test_file && !RUNNERS.iter().any(|(module, _)| text.contains(module)) {
        return None;
    }
    let source = Source::read(text, Syntax::JavaScript);
    let modules: Vec<String> = (0..source.len())
        .filter(|token| is_import(&source, *token))
        .map(|token| unquote(source.text(token), false))
        .collect();
    let has = |name: &str| modules.iter().any(|module| module == name);
    let imported = RUNNERS.iter().find(|(module, _)| has(module));
    let imported = imported.map(|(_, runner)| *runner);
    if imported.is_none() && (!is_test_file || OTHER_RUNNERS.iter().any(|module| has(module))) {
        return None;
    }
    let tests = NodeTests::of(root, path, imported)?;
    let found = find(&source, tests.runner == TestRunner::Node);
    let from = from_folder(&tests.folder, file);
    Some(marks(file, file, Vec::new(), found, |found| {
        Some(command(&tests, &from, found))
    }))
}

fn is_test_file(file: &str) -> bool {
    let (folders, name) = file.rsplit_once('/').unwrap_or(("", file));
    name.contains(".test.")
        || name.contains(".spec.")
        || folders.split('/').any(|folder| folder == "__tests__")
}

/// The module of `from "…"`, `import "…"`, `require("…")`.
fn is_import(source: &Source<'_>, token: usize) -> bool {
    let Some(before) = token.checked_sub(1).filter(|_| source.is_text(token)) else {
        return false;
    };
    let word = match source.is_sign(before, b'(') {
        true => before.checked_sub(1).and_then(|word| source.word(word)),
        false => source.word(before),
    };
    matches!(word, Some("from" | "import" | "require"))
}

fn command(tests: &NodeTests, file: &str, found: &Found) -> Command {
    let name = found
        .path
        .iter()
        .map(|name| {
            let parts: Vec<String> = fixed_parts(name).into_iter().map(escape_pattern).collect();
            parts.join(".*")
        })
        .collect::<Vec<_>>()
        .join(" ");
    let program = program(tests.runner);
    let (caller, mut args): (&str, Vec<String>) = match (tests.runner, tests.manager) {
        (TestRunner::Node, _) => (program, tests.options.clone()),
        (_, "npm") => ("npx", vec![program.into()]),
        (_, "bun") => ("bunx", vec![program.into()]),
        (_, manager) => (manager, vec![program.into()]),
    };
    // The names of the groups and of the test go through spaces; a group's end where a test's
    // begins. `node` takes a group for its tests.
    let is_group = found.kind == TargetKind::Suite;
    let (option, pattern) = match tests.runner {
        TestRunner::Node => {
            args.push("--test".into());
            ("--test-name-pattern", format!("^{name}$"))
        }
        TestRunner::Vitest => {
            args.extend(["run".to_string(), file.to_string()]);
            // vitest puts a space before the first name.
            (
                "-t",
                format!("^ ?{name}{}", if is_group { " " } else { "$" }),
            )
        }
        _ => {
            args.extend(["--runTestsByPath".to_string(), file.to_string()]);
            ("-t", format!("^{name}{}", if is_group { " " } else { "$" }))
        }
    };
    if !found.path.is_empty() {
        args.extend([option.to_string(), pattern]);
    }
    if tests.runner == TestRunner::Node {
        args.push(file.to_string());
    }
    Command {
        language: RunLanguage::JavaScript,
        folder: tests.folder.clone(),
        program: caller.into(),
        args,
        before: None,
    }
}

/// `is_node`: tests may have tests of their own, `t.test("…", …)`.
fn find(source: &Source<'_>, is_node: bool) -> Vec<Found> {
    let mut found: Vec<Found> = Vec::new();
    // The calls around this place: where each ends, which of `found` it is, and what its function
    // calls the test.
    let mut calls: Vec<(usize, usize, Option<&str>)> = Vec::new();
    let mut at = 0;
    while at < source.len() {
        while calls.last().is_some_and(|(end, ..)| *end <= at) {
            calls.pop();
        }
        let outer = calls.last().copied();
        let own = outer.and_then(|(_, _, own)| own).filter(|_| is_node);
        if let Some((kind, open)) = call(source, at, own)
            && let Some(name) = name(source, open)
        {
            let outer = outer.map(|(_, index, _)| &found[index]);
            let mut next = Found::new(kind, &name, source.line(at)).inside(outer, [name.clone()]);
            let end = source.close(open);
            next.end = source.line(end);
            calls.push((end, found.len(), parameter(source, open, end)));
            found.push(next);
            at = open;
        }
        at += 1;
    }
    found
}

/// Whether a test or a group begins at this word, and the `(` before its name.
fn call(source: &Source<'_>, at: usize, own: Option<&str>) -> Option<(TargetKind, usize)> {
    let word = source.word(at)?;
    let kind = if GROUPS.contains(&word) {
        TargetKind::Suite
    } else if TESTS.contains(&word) {
        TargetKind::Test
    } else {
        return None;
    };
    if let Some(before) = at.checked_sub(1) {
        let is_own = source.is_sign(before, b'.')
            && before
                .checked_sub(1)
                .is_some_and(|word| own.is_some() && source.word(word) == own);
        if (source.is_sign(before, b'.') && !is_own) || source.is_word(before, "function") {
            return None;
        }
    }
    let mut at = at + 1;
    while source.is_sign(at, b'.') {
        let word = source.word(at + 1)?;
        at += 2;
        if CALLED.contains(&word) {
            at = after_type(source, at);
            at = match source.is_text(at) {
                true => at + 1,
                false if source.is_sign(at, b'(') => source.close(at) + 1,
                false => return None,
            };
        } else if !PLAIN.contains(&word) {
            return None;
        }
    }
    let open = after_type(source, at);
    source.is_sign(open, b'(').then_some((kind, open))
}

/// What follows `<Row>`, if that stands here.
fn after_type(source: &Source<'_>, at: usize) -> usize {
    if !source.is_sign(at, b'<') {
        return at;
    }
    let mut open = 0;
    let mut end = at;
    while end < source.len() {
        if source.is_sign(end, b'<') {
            open += 1;
        } else if source.is_sign(end, b'>') && !source.is_sign(end - 1, b'=') {
            open -= 1;
            if open == 0 {
                return end + 1;
            }
        }
        end = match source.opens(end) {
            true => source.close(end) + 1,
            false => end + 1,
        };
    }
    at
}

/// The name in the call that opens at `open`. One the code makes (`describe(Price, …)`) stands as
/// `${Price}`: the same as in a template, it may turn out to be anything.
fn name(source: &Source<'_>, open: usize) -> Option<String> {
    let first = open + 1;
    let close = source.close(open);
    let mut end = first;
    while end < close && !source.is_sign(end, b',') {
        end = match source.opens(end) {
            true => source.close(end) + 1,
            false => end + 1,
        };
    }
    if source.is_text(first) && end == first + 1 {
        return Some(unquote(source.text(first), false));
    }
    let is_code = end < close
        && !source.is_sign(first, b'(')
        && !source.is_sign(first, b'{')
        && !matches!(source.word(first), Some("function" | "async"));
    let code = source.between(first, end);
    (is_code && code.len() <= MAX_CODE && !code.contains('\n')).then(|| format!("${{{code}}}"))
}

/// The first parameter of the function given to the call: `t` of `test("…", async (t) => …)`.
fn parameter<'a>(source: &Source<'a>, open: usize, end: usize) -> Option<&'a str> {
    let mut at = open + 1;
    while at < end {
        if source.is_word(at, "function") || source.is_word(at, "async") {
            at += 1;
        } else if source.is_sign(at, b'(') {
            return source.word(at + 1);
        } else if source.word(at).is_some() && source.are_signs(at + 1, "=>") {
            return source.word(at);
        } else if source.opens(at) {
            at = source.close(at) + 1;
        } else {
            at += 1;
        }
    }
    None
}
