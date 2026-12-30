//! Go: `func main`, tests and their subtests.

use std::path::Path;

use super::marking::{escape_pattern, from_folder, marks};
use crate::api::{FileTargets, RunLanguage, TargetKind};
use crate::model::manifests::{folders, relative};
use crate::model::source::{Source, Syntax, unquote};
use crate::model::targets::{Command, Found};

const SYSTEMS: &[&str] = &[
    "aix",
    "android",
    "darwin",
    "dragonfly",
    "freebsd",
    "illumos",
    "ios",
    "js",
    "linux",
    "netbsd",
    "openbsd",
    "plan9",
    "solaris",
    "wasip1",
    "windows",
];

const PROCESSORS: &[&str] = &[
    "386", "amd64", "arm", "arm64", "loong64", "mips", "mips64", "mips64le", "mipsle", "ppc64",
    "ppc64le", "riscv64", "s390x", "wasm",
];

pub(super) fn targets(root: &Path, path: &Path, file: &str, text: &str) -> Option<FileTargets> {
    if !name_fits(file) {
        return None;
    }
    let is_test_file = file.ends_with("_test.go");
    let tag = match constraint(text) {
        None => None,
        Some(tag) => match expression(&tag) {
            Some(true) => None,
            Some(false) => return None,
            // The tests of such a file can't be told from everything else that is ignored.
            None if tag == "ignore" && is_test_file => return None,
            None if !tag.is_empty()
                && tag
                    .chars()
                    .all(|char| char.is_alphanumeric() || "_.".contains(char)) =>
            {
                Some(tag)
            }
            // An expression.
            None => return None,
        },
    };
    let mut found = find(&Source::read(text, Syntax::Go));
    found.retain(|found| found.is_test() == is_test_file);
    let module = folders(root, path)
        .find(|folder| folder.join("go.mod").is_file())
        .unwrap_or(root);
    let module = relative(root, module)?;
    let package = file.rsplit_once('/').map_or("", |(package, _)| package);
    let argument = match from_folder(&module, package).as_str() {
        "" => ".".to_string(),
        inside => format!("./{inside}"),
    };
    let own_file = format!("./{}", from_folder(&module, file));
    let scope = if package.is_empty() { "." } else { package };
    let all: Vec<String> = found
        .iter()
        .filter(|found| found.path.len() == 1)
        .map(|test| escape_pattern(&test.name))
        .collect();
    Some(marks(file, scope, Vec::new(), found, |found| {
        let mut args = if found.is_test() {
            let names: Vec<String> = found
                .path
                .iter()
                .map(|name| format!("^{}$", escape_pattern(name)))
                .collect();
            // All the tests of the file: the others of the package stay out.
            let pattern = match names.is_empty() {
                true => format!("^({})$", all.join("|")),
                false => names.join("/"),
            };
            vec!["test".into(), "-run".into(), pattern, argument.clone()]
        } else {
            vec!["run".into(), argument.clone()]
        };
        match tag.as_deref() {
            // It is a program of one file, called by the file.
            Some("ignore") => args[1] = own_file.clone(),
            Some(tag) => {
                args.splice(1..1, ["-tags".to_string(), tag.to_string()]);
            }
            None => {}
        }
        Some(Command {
            language: RunLanguage::Go,
            folder: module.clone(),
            program: "go".into(),
            args,
            before: None,
        })
    }))
}

/// What has to hold for the file to be built: `//go:build` or the older `// +build` above the
/// package. Several lines of the older form are one expression.
fn constraint(text: &str) -> Option<String> {
    let mut old: Vec<&str> = Vec::new();
    let mut in_comment = false;
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line = line.trim();
        if in_comment || line.starts_with("/*") {
            in_comment = !line.contains("*/");
        } else if let Some(expression) = line.strip_prefix("//go:build") {
            return Some(expression.trim().to_string());
        } else if let Some(comment) = line.strip_prefix("//") {
            old.extend(comment.trim_start().strip_prefix("+build").map(str::trim));
        } else if !line.is_empty() {
            break;
        }
    }
    (!old.is_empty()).then(|| old.join(" && "))
}

/// `x_windows.go`, `x_linux_arm64_test.go`: the name says where the file is built.
fn name_fits(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file);
    let name = name.split('.').next().unwrap_or(name);
    // The first word is only a name, a system's too.
    let mut words: Vec<&str> = name.split('_').skip(1).collect();
    words.pop_if(|word| *word == "test");
    let processor = words.pop_if(|word| PROCESSORS.contains(word));
    let system = words.pop_if(|word| SYSTEMS.contains(word));
    [processor, system]
        .into_iter()
        .flatten()
        .all(|word| fits(word) == Some(true))
}

/// Whether what `go` knows by itself holds here: the system, the processor, the compiler. None — it
/// is a tag of the project, or an expression.
fn fits(tag: &str) -> Option<bool> {
    let system = match std::env::consts::OS {
        "macos" => "darwin",
        other => other,
    };
    let processor = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        "x86_64" => "amd64",
        other => other,
    };
    match tag {
        "unix" => Some(cfg!(unix)),
        "cgo" | "gc" => Some(true),
        "gccgo" | "race" | "msan" | "asan" => Some(false),
        _ if SYSTEMS.contains(&tag) => Some(tag == system),
        _ if PROCESSORS.contains(&tag) => Some(tag == processor),
        _ => {
            let version = tag.strip_prefix("go1.")?;
            version
                .chars()
                .all(|char| char.is_ascii_digit())
                .then_some(true)
        }
    }
}

fn find(source: &Source<'_>) -> Vec<Found> {
    let mut found: Vec<Found> = Vec::new();
    // The tests around this place: where each ends, which of `found` it is (none — its name is made
    // by the code, so nothing inside can be asked for), and what its function calls the test.
    let mut tests: Vec<(usize, Option<usize>, &str)> = Vec::new();
    let mut is_program = false;
    // The end of the outermost block around this place.
    let mut block = 0;
    for at in 0..source.len() {
        while tests.last().is_some_and(|(end, ..)| *end <= at) {
            tests.pop();
        }
        if at >= block && source.is_word(at, "package") {
            is_program |= source.is_word(at + 1, "main");
        } else if at >= block && source.is_word(at, "func") && source.is_sign(at + 2, b'(') {
            let name = source.word(at + 1).unwrap_or_default();
            let parameters = at + 2;
            let body = source.close(parameters) + 1;
            let own = test_parameter(source, parameters);
            let kind = if name == "main" && is_program {
                TargetKind::Main
            } else if is_test_name(name) && own.is_some() {
                TargetKind::Test
            } else {
                continue;
            };
            if !source.is_sign(body, b'{') {
                continue;
            }
            let mut next = Found::new(kind, name, source.line(at));
            next.end = source.line(source.close(body));
            if let Some(own) = own.filter(|_| kind == TargetKind::Test) {
                next.path.push(name.to_string());
                tests.push((source.close(body), Some(found.len()), own));
            }
            found.push(next);
        } else if let Some((_, outer, own)) = tests.last().copied()
            && source.is_word(at, "Run")
            && source.is_sign(at + 1, b'(')
            && at >= 2
            && source.is_sign(at - 1, b'.')
            && source.is_word(at - 2, own)
        {
            let end = source.close(at + 1);
            let name = (source.is_text(at + 2) && source.is_sign(at + 3, b','))
                .then(|| source.text(at + 2))
                .map(|name| unquote(name, name.starts_with('`')));
            let index = outer.zip(name).map(|(outer, name)| {
                let way = printed(&name);
                let mut next = Found::new(TargetKind::Test, &name, source.line(at))
                    .inside(Some(&found[outer]), way.split('/').map(String::from));
                next.end = source.line(end);
                found.push(next);
                found.len() - 1
            });
            // `func(t *testing.T)` after the name.
            let inner = (at + 2..end)
                .find(|token| source.is_word(*token, "func"))
                .and_then(|function| test_parameter(source, function + 1));
            if let Some(own) = inner {
                tests.push((end, index, own));
            }
        }
        if source.opens(at) {
            block = block.max(source.close(at));
        }
    }
    found
}

/// `TestX`, `Test_x`, `Test`; `Testing` is no test.
fn is_test_name(name: &str) -> bool {
    name.strip_prefix("Test")
        .is_some_and(|rest| !rest.starts_with(char::is_lowercase))
}

/// `t` of `(t *testing.T)`.
fn test_parameter<'a>(source: &Source<'a>, open: usize) -> Option<&'a str> {
    let is_test = source.is_sign(open, b'(')
        && source.is_sign(open + 2, b'*')
        && source.is_word(open + 3, "testing")
        && source.is_sign(open + 4, b'.')
        && source.is_word(open + 5, "T")
        && source.is_sign(open + 6, b')');
    source.word(open + 1).filter(|_| is_test)
}

/// The name of a subtest as `go test` prints it and takes it.
fn printed(name: &str) -> String {
    if name.is_empty() {
        return "#00".to_string();
    }
    name.chars()
        .map(|char| if char.is_whitespace() { '_' } else { char })
        .collect()
}

/// Only evaluate expressions made entirely of known tags, including branches
/// whose truth value could otherwise be short-circuited.
fn expression(text: &str) -> Option<bool> {
    let mut rest = text.trim();
    let result = disjunction(&mut rest, 0)?;
    rest.is_empty().then_some(result)
}

fn disjunction(text: &mut &str, depth: usize) -> Option<bool> {
    if depth > 64 {
        return None;
    }
    let mut any = false;
    loop {
        let mut all = true;
        loop {
            let negate = text.starts_with('!');
            if negate {
                *text = text[1..].trim_start()
            }
            let value = if let Some(inner) = text.strip_prefix('(') {
                *text = inner.trim_start();
                let result = disjunction(text, depth + 1)?;
                *text = text.strip_prefix(')')?.trim_start();
                result
            } else {
                let end = text
                    .find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '.')))
                    .unwrap_or(text.len());
                let (name, after) = text.split_at(end);
                *text = after.trim_start();
                fits(name)?
            };
            all &= value != negate;
            let Some(after) = text.strip_prefix("&&") else {
                break;
            };
            *text = after.trim_start();
        }
        any |= all;
        let Some(after) = text.strip_prefix("||") else {
            break;
        };
        *text = after.trim_start();
    }
    Some(any)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn known_conditions_only() {
        assert_eq!(expression("!windows"), Some(!cfg!(windows)));
        assert_eq!(
            expression("linux || darwin"),
            Some(matches!(std::env::consts::OS, "linux" | "macos"))
        );
        assert_eq!(expression("unix && !cgo"), Some(false));
        assert_eq!(expression("!(race || !gc) && cgo"), Some(true));
        assert_eq!(expression("gc || integration"), None);
        assert_eq!(expression("!gc && local"), None);
        assert_eq!(expression("gc || race && race"), Some(true));
        assert_eq!(expression("gc &&"), None);
    }
}
