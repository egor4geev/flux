//! Python: `if __name__ == "__main__"`, and what pytest takes for tests.

use std::path::Path;

use super::marking::{drop_empty_groups, from_folder, marks};
use crate::api::{FileTargets, RunLanguage, TargetKind};
use crate::model::manifests::PythonProject;
use crate::model::source::{Source, Syntax};
use crate::model::targets::{Command, Found};

pub(super) fn targets(root: &Path, path: &Path, file: &str, text: &str) -> Option<FileTargets> {
    let name = file.rsplit('/').next().unwrap_or(file);
    let is_test_file = PythonProject::is_test_file(name);
    if !is_test_file && !text.contains("__main__") {
        return None;
    }
    let source = Source::read(text, Syntax::Python);
    let mut found = find(&source);
    found.retain(|found| is_test_file || !found.is_test());
    let project = PythonProject::around(root, path)?;
    let from = from_folder(&project.folder, file);
    let cases = match is_test_file && !imports_pytest(&source) {
        true => test_cases(&source, &found),
        false => Vec::new(),
    };
    let module =
        module(&from).filter(|_| !cases.is_empty() && !PythonProject::has_pytest(root, path));
    let is_case =
        |path: &[String]| path.len() <= 2 && path.first().is_some_and(|name| cases.contains(name));
    // All the tests of the file have to be of that kind for it to be called whole.
    let is_whole = (found.iter()).all(|found| !found.is_test() || is_case(&found.path));
    Some(marks(file, file, Vec::new(), found, |found| {
        let is_unittest = is_case(&found.path) || (found.path.is_empty() && is_whole);
        let (program, args) =
            if let Some(module) = module.as_ref().filter(|_| found.is_test() && is_unittest) {
                let [program, args @ ..] = project.unittest();
                let mut test = vec![module.clone()];
                test.extend(found.path.iter().cloned());
                let args = args.into_iter().map(String::from);
                (program, args.chain([test.join(".")]).collect())
            } else if found.is_test() {
                let [program, args @ ..] = project.pytest();
                let mut test = vec![from.clone()];
                test.extend(found.path.iter().cloned());
                let args = args.into_iter().map(String::from);
                (program, args.chain([test.join("::")]).collect())
            } else {
                (project.interpreter.as_str(), vec![from.clone()])
            };
        Some(Command {
            language: RunLanguage::Python,
            folder: project.folder.clone(),
            program: program.to_string(),
            args,
            before: None,
        })
    }))
}

/// The file as unittest calls it: `tests.test_orbit`.
fn module(file: &str) -> Option<String> {
    let names: Vec<&str> = file.strip_suffix(".py")?.split('/').collect();
    let is_name = |name: &&str| {
        !name.is_empty()
            && name
                .chars()
                .all(|char| char.is_alphanumeric() || char == '_')
    };
    names.iter().all(is_name).then(|| names.join("."))
}

/// `import pytest`, `from pytest import …`.
fn imports_pytest(source: &Source<'_>) -> bool {
    (1..source.len()).any(|at| {
        source.is_word(at, "pytest") && matches!(source.word(at - 1), Some("import" | "from"))
    })
}

/// The classes of the file that are a `TestCase` by what they are made of.
fn test_cases(source: &Source<'_>, found: &[Found]) -> Vec<String> {
    (1..source.len())
        .filter(|at| source.is_word(at - 1, "class") && has_test_case(source, at + 1))
        .filter_map(|at| source.word(at))
        .filter(|name| {
            (found.iter())
                .any(|found| found.kind == TargetKind::Suite && found.path == [name.to_string()])
        })
        .map(String::from)
        .collect()
}

fn find(source: &Source<'_>) -> Vec<Found> {
    let mut found: Vec<Found> = Vec::new();
    // The blocks around this place: how far each stands from the edge, and which of `found` it is.
    let mut blocks: Vec<(usize, Option<usize>)> = Vec::new();
    let mut at = 0;
    while at < source.len() {
        let goes_on = at > 0 && source.is_sign(at - 1, b'\\');
        if let Some(indent) = source.indent(at).filter(|_| !goes_on) {
            close_blocks(source, at, indent, &mut blocks, &mut found);
            let start = at + usize::from(source.is_word(at, "async"));
            let outer = blocks.last().copied();
            // In a function there are no tests, nor in a class that is no group.
            let in_group = outer.is_none_or(|(_, index)| {
                index.is_some_and(|index| found[index].kind == TargetKind::Suite)
            });
            let next = match source.word(start) {
                Some("def") => source
                    .word(start + 1)
                    .filter(|name| name.starts_with("test") && in_group)
                    .map(|name| (TargetKind::Test, name)),
                Some("class") => source
                    .word(start + 1)
                    .filter(|name| in_group && is_group(source, name, start + 2))
                    .map(|name| (TargetKind::Suite, name)),
                Some("if") if indent == 0 && is_main(source, start + 1) => {
                    Some((TargetKind::Main, "main"))
                }
                _ => None,
            };
            if let Some((kind, name)) = next {
                let outer = outer
                    .and_then(|(_, index)| index)
                    .map(|index| &found[index]);
                let next = match kind {
                    TargetKind::Main => Found::new(kind, name, source.line(at)),
                    _ => Found::new(kind, name, source.line(at)).inside(outer, [name.to_string()]),
                };
                blocks.push((indent, Some(found.len())));
                found.push(next);
            } else if matches!(source.word(start), Some("def" | "class")) {
                blocks.push((indent, None));
            }
        }
        // What is in brackets goes on whatever its lines begin with; brackets that nothing closes
        // are still being typed.
        let end = source.close(at);
        at = match source.opens(at) && end < source.len() {
            true => end + 1,
            false => at + 1,
        };
    }
    close_blocks(source, source.len(), 0, &mut blocks, &mut found);
    drop_empty_groups(&mut found);
    found
}

/// A line that stands no further than a block ends it.
fn close_blocks(
    source: &Source<'_>,
    at: usize,
    indent: usize,
    blocks: &mut Vec<(usize, Option<usize>)>,
    found: &mut [Found],
) {
    while let Some((_, block)) = blocks.pop_if(|(edge, _)| *edge >= indent) {
        if let Some(block) = block {
            found[block].end = source.end_line(at.saturating_sub(1));
        }
    }
}

/// `class Test…`, or any that is a `TestCase`.
fn is_group(source: &Source<'_>, name: &str, bases: usize) -> bool {
    name.starts_with("Test") || has_test_case(source, bases)
}

fn has_test_case(source: &Source<'_>, bases: usize) -> bool {
    source.is_sign(bases, b'(')
        && (bases..source.close(bases)).any(|token| {
            source
                .word(token)
                .is_some_and(|base| base.ends_with("TestCase"))
        })
}

/// `__name__ == "__main__"`, whichever comes first.
fn is_main(source: &Source<'_>, at: usize) -> bool {
    let at = at + usize::from(source.is_sign(at, b'('));
    let is_main = |token| matches!(source.text(token), "\"__main__\"" | "'__main__'");
    source.are_signs(at + 1, "==")
        && ((source.is_word(at, "__name__") && is_main(at + 3))
            || (is_main(at) && source.is_word(at + 3, "__name__")))
}
