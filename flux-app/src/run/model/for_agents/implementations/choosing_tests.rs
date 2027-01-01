use std::path::Path;

use flux_platform::Printed;
use flux_run::{RunTarget, TestId};

use crate::run::model::for_agents::Fit;
use crate::run::model::tabs::RunTab;

/// The tests of the file `path` with this `text`, or the one of them that `test` names.
pub(crate) fn test_target(
    root: &Path,
    path: &Path,
    text: &str,
    test: Option<&str>,
) -> Result<RunTarget, String> {
    let found = flux_run::detect_targets(root, path, text);
    let Some(name) = test else {
        return found.all_tests.ok_or_else(|| {
            "Flux finds no tests in this file. run_list_configs has the project's test \
             configurations."
                .into()
        });
    };
    let id = choose(
        found
            .targets
            .iter()
            .filter_map(|target| target.test.as_ref()),
        name,
    )?;
    let mut targets = found.targets.iter();
    let target = targets.find(|target| target.test.as_ref() == Some(id));
    target.cloned().ok_or_else(|| no_test(name))
}

/// What a run has printed, or one of its tests.
pub(crate) fn output_of(run: &RunTab, test: Option<&str>) -> Result<Printed, String> {
    match (&run.tests, test) {
        (Some(tests), None) => Ok(tests.output().printed()),
        (Some(tests), Some(name)) => {
            let output = tests.test_output(choose(tests.test_ids(), name)?);
            Ok(output.map(|output| output.printed()).unwrap_or_default())
        }
        (None, None) => Ok(run.output.read()),
        (None, Some(_)) => Err(match run.is_active() {
            true => "No test of this run is known yet. Leave test out, or wait.",
            false => "This run has no tests. Leave test out to read all that it printed.",
        }
        .into()),
    }
}

/// The test that `name` names best; two that fit alike are listed.
fn choose<'a>(tests: impl Iterator<Item = &'a TestId>, name: &str) -> Result<&'a TestId, String> {
    let mut fitting: Vec<(Fit, &TestId)> =
        tests.filter_map(|id| Some((fit(id, name)?, id))).collect();
    fitting.sort_by_key(|(fit, _)| *fit);
    let Some((best, id)) = fitting.first().copied() else {
        return Err(no_test(name));
    };
    let alike: Vec<String> = fitting
        .iter()
        .take_while(|(fit, _)| *fit == best)
        .map(|(_, id)| whole_name(id))
        .collect();
    match alike.len() {
        1 => Ok(id),
        _ => Err(format!(
            "Several tests fit {name}. Use one of the full names:\n{}",
            alike.join("\n")
        )),
    }
}

fn fit(id: &TestId, name: &str) -> Option<Fit> {
    let path = id.path.join("::");
    if whole_name(id) == name {
        Some(Fit::Whole)
    } else if path == name || id.path.join(" ") == name {
        Some(Fit::Path)
    } else if id.path.last().is_some_and(|last| last == name) {
        Some(Fit::Last)
    } else {
        path.contains(name).then_some(Fit::Part)
    }
}

fn whole_name(id: &TestId) -> String {
    format!("{}::{}", id.scope, id.path.join("::"))
}

fn no_test(name: &str) -> String {
    format!("No test is named {name}. Check the name and the file.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_that_fit_alike_are_listed() {
        let ids = [
            TestId::new("a", ["one", "adds"]),
            TestId::new("a", ["two", "adds"]),
            TestId::new("a", ["two", "adds twice"]),
        ];
        let several = choose(ids.iter(), "adds").unwrap_err();
        assert!(several.ends_with("a::one::adds\na::two::adds"), "{several}");
        assert_eq!(choose(ids.iter(), "one::adds"), Ok(&ids[0]));
        assert_eq!(choose(ids.iter(), "a::two::adds"), Ok(&ids[1]));
        assert_eq!(choose(ids.iter(), "twice"), Ok(&ids[2]));
        assert!(choose(ids.iter(), "divides").is_err());
    }
}
