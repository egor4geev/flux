use std::collections::HashSet;

use crate::api::{ConfigSource, FileTargets, RunConfig, RunKind, RunTarget, TargetKind, TestId};
use crate::model::targets::{Command, Found};

/// Makes the marks of what was found in `file` (from the project). `scope` is where the runner
/// starts from ([`TestId::scope`]), `whole` the path of all the tests of the file in it. What
/// `command` doesn't know how to run gets no mark.
pub(in crate::model::targets) fn marks(
    file: &str,
    scope: &str,
    whole: Vec<String>,
    mut found: Vec<Found>,
    command: impl Fn(&Found) -> Option<Command>,
) -> FileTargets {
    found.sort_by_key(|found| found.line);
    // One mark a line: of the group rather than of the test that begins at the same line.
    found.dedup_by_key(|found| found.line);
    let targets: Vec<RunTarget> = found
        .iter()
        .filter_map(|found| Some(target(file, scope, found, command(found)?)))
        .collect();
    let all_tests = targets
        .iter()
        .any(|target| target.test.is_some())
        .then(|| {
            let name = file.rsplit('/').next().unwrap_or(file);
            let mut all = Found::new(TargetKind::Suite, name, 0);
            all.path = whole;
            Some(target(file, scope, &all, command(&all)?))
        })
        .flatten();
    FileTargets { targets, all_tests }
}

fn target(file: &str, scope: &str, found: &Found, command: Command) -> RunTarget {
    let test = found
        .is_test()
        .then(|| TestId::new(scope, found.path.iter().cloned()));
    let id = match (&test, found.kind) {
        (Some(test), _) => format!("mark-{}-{}", test.scope, test.path.join("::")),
        (None, TargetKind::Main) => format!("mark-{file}-main"),
        (None, _) => format!("mark-{file}-{}", found.name),
    };
    let kind = match found.kind {
        TargetKind::Main => RunKind::App,
        TargetKind::Test | TargetKind::Suite => RunKind::Test,
        TargetKind::Script => RunKind::Script,
    };
    RunTarget {
        line: found.line,
        end: found.end,
        kind: found.kind,
        name: found.name.clone(),
        test,
        config: RunConfig {
            id,
            name: found.name.clone(),
            kind,
            language: command.language,
            source: ConfigSource::Auto,
            source_label: file.to_string(),
            command: command.program,
            args: command.args,
            cwd: Some(match command.folder {
                folder if folder.is_empty() => "${projectRoot}".to_string(),
                folder => folder,
            }),
            pre_launch: command.before,
            env: Vec::new(),
            debug: None,
        },
    }
}

/// Leaves only the groups that have tests.
pub(in crate::model::targets) fn drop_empty_groups(found: &mut Vec<Found>) {
    let tests: HashSet<Vec<String>> = found
        .iter()
        .filter(|found| found.kind == TargetKind::Test)
        .flat_map(|test| (1..test.path.len()).map(|length| test.path[..length].to_vec()))
        .collect();
    found.retain(|found| found.kind != TargetKind::Suite || tests.contains(&found.path));
}

/// The text as a regular expression for itself, in JavaScript and in Go.
pub(in crate::model::targets) fn escape_pattern(text: &str) -> String {
    let mut pattern = String::with_capacity(text.len());
    for char in text.chars() {
        if r"\.+*?()|[]{}^$".contains(char) {
            pattern.push('\\');
        }
        pattern.push(char);
    }
    pattern
}

/// The file `path` from the folder `folder`, both from the project.
pub(in crate::model::targets) fn from_folder(folder: &str, path: &str) -> String {
    path.strip_prefix(folder)
        .map_or(path, |rest| rest.trim_start_matches('/'))
        .to_string()
}
