//! Rust: `fn main`, tests and the modules that hold them.

use std::path::Path;

use super::marking::{drop_empty_groups, marks};
use crate::api::{FileTargets, RunLanguage, TargetKind};
use crate::model::manifests::{CargoPackage, CargoTarget, relative};
use crate::model::source::{Source, Syntax};
use crate::model::targets::{Command, Found};

/// Macros that leave the functions inside of them as they are written; of the others nothing is
/// known.
const PLAIN_MACROS: &[&str] = &["proptest", "cfg_if"];

/// Attributes that make no test of a function; what the others do isn't known.
const PLAIN_ATTRIBUTES: &[&str] = &[
    "allow",
    "cfg",
    "cfg_attr",
    "cold",
    "deny",
    "deprecated",
    "doc",
    "expect",
    "forbid",
    "inline",
    "must_use",
    "no_mangle",
    "should_panic",
    "skip",
    "target_feature",
    "track_caller",
    "warn",
    "fixture",
    "instrument",
    "main",
];

/// A command line has its limits: a group of more tests is asked for by its name.
const MAX_NAMES: usize = 100;

pub(super) fn targets(root: &Path, path: &Path, file: &str, text: &str) -> Option<FileTargets> {
    let package = CargoPackage::around(root, path)?;
    let name = package.name()?;
    let own = relative(package.folder(), path)?;
    let (target, modules) = package.target_of(&own)?;
    let (mut found, has_unknown) = find(&Source::read(text, Syntax::Rust));
    found.retain(|found| found.kind != TargetKind::Main || (modules.is_empty() && runs(&target)));
    for found in &mut found {
        if found.is_test() {
            found.path.splice(0..0, modules.iter().cloned());
        }
    }
    let folder = relative(root, package.folder())?;
    let scope = match folder.as_str() {
        "" => target.source.clone(),
        folder => format!("{folder}/{}", target.source),
    };
    let start = package.start_folder(root);
    let tests: Vec<Found> = (found.iter())
        .filter(|found| found.kind == TargetKind::Test)
        .cloned()
        .collect();
    let whole = modules.clone();
    Some(marks(file, &scope, modules, found, |found| {
        Some(Command {
            language: RunLanguage::Rust,
            folder: start.clone(),
            program: "cargo".into(),
            args: arguments(name, &target, found, &{
                let is_unknown = found.has_cases || (has_unknown && found.path == whole);
                names(found, &tests).filter(|_| !is_unknown)
            }),
            before: None,
        })
    }))
}

/// `fn main` of the target is a program, not a leftover beside the harness of its tests.
fn runs(target: &CargoTarget) -> bool {
    match target.kind {
        "lib" => false,
        "test" => !target.harness,
        _ => true,
    }
}

/// The tests of `found` to be asked for one by one: by the name of a group the harness takes all
/// that have it anywhere in theirs, `tests::` of the other modules too. None when they can't all be
/// named.
fn names(found: &Found, tests: &[Found]) -> Option<Vec<String>> {
    let inside: Vec<&Found> = tests
        .iter()
        .filter(|test| test.path.starts_with(&found.path))
        .collect();
    let can_be = inside.len() <= MAX_NAMES && inside.iter().all(|test| !test.has_cases);
    can_be.then(|| {
        let mut names: Vec<String> = inside.iter().map(|test| test.path.join("::")).collect();
        names.dedup();
        names
    })
}

/// `names`: the tests to ask for; none — by the beginning of their names.
fn arguments(
    package: &str,
    target: &CargoTarget,
    found: &Found,
    names: &Option<Vec<String>>,
) -> Vec<String> {
    let command = match (found.is_test(), target.kind) {
        (true, _) | (_, "test") => "test",
        (_, "bench") => "bench",
        _ => "run",
    };
    let mut args = vec![command.to_string(), "-p".into(), package.to_string()];
    args.push(format!("--{}", target.kind));
    if target.kind != "lib" {
        args.push(target.name.clone());
    }
    if !target.features.is_empty() {
        args.extend(["--features".to_string(), target.features.join(",")]);
    }
    if found.path.is_empty() {
        return args;
    }
    args.push("--".into());
    if names.is_some() {
        args.push("--exact".into());
    }
    if found.ignored {
        args.push("--include-ignored".into());
    }
    match names {
        Some(names) => args.extend(names.iter().cloned()),
        None => args.push(format!("{}::", found.path.join("::"))),
    }
    args
}

/// `path`s are from the file: the modules on the way to it aren't there yet. And whether the file
/// may have tests that aren't among the found.
fn find(source: &Source<'_>) -> (Vec<Found>, bool) {
    let mut found: Vec<Found> = Vec::new();
    // The modules around this place: where each ends and which of `found` it is.
    let mut modules: Vec<(usize, usize)> = Vec::new();
    // The end of the outermost block around this place, and of the function.
    let mut block = 0;
    let mut function_end = 0;
    // An attribute above the next function may make a test of it.
    let mut is_unknown = false;
    let mut has_unknown = false;
    // What the attributes above say of the next function.
    let mut next = Found::new(TargetKind::Main, "", 0);
    let mut at = 0;
    while at < source.len() {
        while modules.last().is_some_and(|(end, _)| *end <= at) {
            modules.pop();
        }
        if source.is_sign(at, b'#') {
            let inner = usize::from(source.is_sign(at + 1, b'!'));
            if let Some(end) = attribute_end(source, at + 1 + inner) {
                if inner == 0 {
                    is_unknown |= !read_attribute(source, at + 2, end, &mut next);
                }
                at = end + 1;
                continue;
            }
        }
        let outer = modules.last().map(|(_, index)| *index);
        match source.word(at) {
            Some("fn") => {
                let mut function =
                    std::mem::replace(&mut next, Found::new(TargetKind::Main, "", 0));
                let is_unknown = std::mem::take(&mut is_unknown);
                if let (Some(name), Some(body)) = (source.word(at + 1), body(source, at + 2)) {
                    let is_main =
                        name == "main" && at >= block && function.kind == TargetKind::Main;
                    if function.kind == TargetKind::Test {
                        function.path = outer
                            .map(|outer| found[outer].path.clone())
                            .unwrap_or_default();
                        function.path.push(name.to_string());
                    }
                    if is_main || function.kind == TargetKind::Test {
                        function.name = name.to_string();
                        function.line = source.line(at);
                        function.end = source.line(source.close(body));
                        function.has_cases |= takes_cases(source, at + 2, body);
                        found.push(function);
                    } else if is_unknown && at >= function_end {
                        has_unknown = true;
                        mark_unknown(&modules, &mut found);
                    }
                    block = block.max(source.close(body));
                    function_end = function_end.max(source.close(body));
                    at = body + 1;
                    continue;
                }
            }
            Some("mod") if source.is_sign(at + 2, b'{') => {
                if let Some(name) = source.word(at + 1) {
                    let end = source.close(at + 2);
                    let mut module = Found::new(TargetKind::Suite, name, source.line(at))
                        .inside(outer.map(|outer| &found[outer]), [name.to_string()]);
                    module.end = source.line(end);
                    modules.push((end, found.len()));
                    found.push(module);
                    block = block.max(end);
                    at += 3;
                    continue;
                }
            }
            // Its tests are in another file.
            Some("mod") if source.is_sign(at + 2, b';') => mark_unknown(&modules, &mut found),
            Some(name) if source.is_sign(at + 1, b'!') && !PLAIN_MACROS.contains(&name) => {
                // `macro_rules! name { … }` has a name before its body.
                let body = at + 2 + usize::from(source.word(at + 2).is_some());
                if source.opens(body) {
                    if at >= function_end && makes_items(source, at, name) {
                        has_unknown = true;
                        mark_unknown(&modules, &mut found);
                    }
                    at = source.close(body) + 1;
                    continue;
                }
            }
            _ => {}
        }
        if source.opens(at) {
            block = block.max(source.close(at));
        }
        if source.is_sign(at, b';') || source.is_sign(at, b'{') || source.is_sign(at, b'}') {
            next = Found::new(TargetKind::Main, "", 0);
            is_unknown = false;
        }
        at += 1;
    }
    drop_empty_groups(&mut found);
    (found, has_unknown)
}

/// Not all the tests of the modules around this place can be named.
fn mark_unknown(modules: &[(usize, usize)], found: &mut [Found]) {
    for (_, module) in modules {
        found[*module].has_cases = true;
    }
}

/// `name! { … }` at `at` stands where functions do, and not in an expression.
fn makes_items(source: &Source<'_>, at: usize, name: &str) -> bool {
    let mut start = at;
    while start >= 3 && source.are_signs(start - 2, "::") {
        start -= 3;
    }
    !matches!(name, "macro_rules" | "thread_local")
        && (start == 0 || b";{}]".iter().any(|sign| source.is_sign(start - 1, *sign)))
}

/// Where the attribute whose `[` is `open` ends; none of one that is still being typed: it has
/// taken in the code below.
fn attribute_end(source: &Source<'_>, open: usize) -> Option<usize> {
    if !source.is_sign(open, b'[') {
        return None;
    }
    let end = source.close(open);
    let is_cut = !source.is_sign(end, b']')
        || (open..end.min(open + 400)).any(|token| source.is_word(token, "fn"));
    (!is_cut).then_some(end)
}

/// `#[test]`, `#[tokio::test(…)]`, `#[rstest]`, `#[test_case(…)]`, `#[ignore = "…"]`. Whether it is
/// known what the attribute does.
fn read_attribute(source: &Source<'_>, from: usize, end: usize, next: &mut Found) -> bool {
    let mut names = Vec::new();
    let mut at = from;
    while at < end
        && let Some(name) = source.word(at)
    {
        names.push(name);
        if !source.are_signs(at + 1, "::") {
            break;
        }
        at += 3;
    }
    let Some(last) = names.last() else {
        return true;
    };
    let cases = matches!(*last, "test_case" | "case") || names[0] == "test_case";
    let is_test = cases || matches!(*last, "test" | "rstest");
    if is_test {
        next.kind = TargetKind::Test;
    }
    next.has_cases |= cases;
    next.ignored |= *last == "ignore";
    is_test || *last == "ignore" || PLAIN_ATTRIBUTES.contains(last)
}

/// `rstest` makes a test of every `#[case]` and `#[values]` of the parameters.
fn takes_cases(source: &Source<'_>, from: usize, body: usize) -> bool {
    (from..body).any(|token| {
        source.are_signs(token, "#[")
            && matches!(source.word(token + 2), Some("case" | "values" | "files"))
    })
}

/// The `{` of the function whose name ends before `from`; none of one without a body.
fn body(source: &Source<'_>, from: usize) -> Option<usize> {
    let mut at = from;
    while at < source.len() {
        if source.is_sign(at, b'{') {
            return Some(at);
        }
        if source.is_sign(at, b';')
            || source.is_sign(at, b'}')
            || source.is_word(at, "fn") && !source.is_sign(at + 1, b'(')
        {
            return None;
        }
        at = if source.opens(at) {
            source.close(at) + 1
        } else {
            at + 1
        };
    }
    None
}

#[cfg(test)]
mod tests {
    #[test]
    fn saved_module_is_open_to_future_tests() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir(root.join("src")).unwrap();
        std::fs::write(
            root.join("Cargo.toml"),
            "[package]\nname='sample'\nversion='0.1.0'",
        )
        .unwrap();
        let path = root.join("src/lib.rs");
        let text = "mod a {\n#[test] fn one(){}\n#[test] fn two(){}\n}";
        std::fs::write(&path, text).unwrap();
        let file = crate::detect_targets(root, &path, text);
        let suite = &file.targets[0];
        assert!(
            suite
                .config
                .args
                .ends_with(&["--exact".into(), "a::one".into(), "a::two".into()])
        );
        assert!(
            suite
                .configuration_to_save()
                .args
                .ends_with(&["--".into(), "a::".into()])
        );
        assert_eq!(
            file.targets[1].configuration_to_save(),
            file.targets[1].config
        );
    }
}
