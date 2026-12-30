use crate::model::{
    launch::{go_folder, has},
    manifests::read,
    parsing::{GoParser, Paths, RunParser, clean},
};
use crate::{TestEvent, TestId, TestLaunch, TestResult, TestStatus};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

impl GoParser {
    pub(in crate::model::parsing) fn new(launch: &TestLaunch) -> Self {
        let mut paths = Paths::new(launch);
        paths.cwd =
            flux_platform::path_style::canonicalize(&go_folder(&launch.spec)).unwrap_or(paths.cwd);
        let modules = modules(&paths.cwd, &paths.canonical);
        let args = launch.arguments();
        let filtered = has(
            &args,
            &[
                "-run",
                "--run",
                "-test.run",
                "--test.run",
                "-skip",
                "--skip",
                "-failfast",
                "--failfast",
                "-short",
                "--short",
            ],
        ) || args.iter().any(|a| a.ends_with(".go"));
        Self {
            paths,
            modules,
            active: Default::default(),
            aborted: Default::default(),
            filtered,
            places: Default::default(),
            seen: Default::default(),
        }
    }

    fn scope(&self, pkg: &str) -> String {
        for (module, folder) in &self.modules {
            if let Some(tail) = pkg.strip_prefix(module)
                && (tail.is_empty() || tail.starts_with('/'))
            {
                return self
                    .paths
                    .scope(&folder.join(tail.trim_start_matches('/')).to_string_lossy());
            }
        }
        self.paths.scope(".")
    }
}

fn modules(cwd: &Path, root: &Path) -> Vec<(String, PathBuf)> {
    let mut folders = Vec::new();
    for dir in cwd.ancestors().take_while(|d| d.starts_with(root)) {
        if folders.is_empty() && dir.join("go.mod").is_file() {
            folders.push(dir.to_owned())
        }
        if let Some(work) = read(dir, "go.work") {
            let mut list = false;
            for line in work.lines() {
                let line = line.split("//").next().unwrap_or_default().trim();
                if line == ")" {
                    list = false;
                    continue;
                }
                let value = if list {
                    line
                } else if let Some(rest) = line
                    .strip_prefix("use")
                    .and_then(|s| s.strip_prefix(char::is_whitespace))
                {
                    rest.trim()
                } else {
                    continue;
                };
                if value == "(" {
                    list = true;
                    continue;
                }
                if value.is_empty() {
                    continue;
                }
                let path = dir.join(value.trim_matches(['"', '`']));
                if let Ok(folder) = flux_platform::path_style::canonicalize(&path)
                    && folder.starts_with(root)
                {
                    folders.push(folder)
                }
            }
            break;
        }
    }
    // The user can open a subtree of a module. Only read the ancestor
    // manifest: package scopes and stack locations remain project-relative.
    if folders.is_empty()
        && cwd.starts_with(root)
        && let Some(parent) = root
            .ancestors()
            .skip(1)
            .find(|p| p.join("go.mod").is_file())
    {
        folders.push(parent.to_owned());
    }
    folders.sort();
    folders.dedup();
    let mut modules: Vec<_> = folders
        .into_iter()
        .filter_map(|folder| {
            let text = read(&folder, "go.mod")?;
            let name = text.lines().find_map(|line| {
                let mut words = line.split_whitespace();
                if words.next()? != "module" {
                    return None;
                }
                Some(words.next()?.trim_matches('"').to_owned())
            })?;
            Some((name, folder))
        })
        .collect();
    modules.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
    modules
}

impl RunParser for GoParser {
    fn line(&mut self, line: &str, _: Instant, events: &mut Vec<TestEvent>) {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(line) else {
            events.push(TestEvent::Output(format!("{line}\n")));
            return;
        };
        let action = value["Action"].as_str().unwrap_or_default();
        let scope = self.scope(value["Package"].as_str().unwrap_or_default());
        let test = value["Test"]
            .as_str()
            .map(|name| TestId::new(&scope, name.split('/').take(128)));
        if let Some(text) = value["Output"].as_str() {
            let folder = self.paths.root.join(&scope);
            let plain = clean(text, false);
            if plain.lines().any(|line| {
                ["panic:", "fatal error:", "test timed out", "signal:"]
                    .iter()
                    .any(|word| line.trim_start().starts_with(word))
            }) {
                self.aborted.insert(scope.clone());
            }
            let text = clean(text, true);
            events.push(TestEvent::Output(text.clone()));
            if let Some(test) = test
                && value["OutputType"] != "frame"
                && !plain.trim_start().starts_with("=== ")
                && !plain.trim_start().starts_with("--- ")
            {
                if let Some(place) = self.paths.place(&plain, &folder, "") {
                    self.places.insert(test.clone(), place);
                }
                events.push(TestEvent::TestOutput { test, text });
            }
            return;
        }
        let Some(test) = test else {
            if !self.filtered
                && !self.aborted.contains(&scope)
                && self.active.get(&scope).is_none_or(|tests| tests.is_empty())
                && matches!(action, "pass" | "fail" | "skip")
                && (action != "fail" || self.seen.contains(&scope))
            {
                events.push(TestEvent::Whole(scope));
            }
            return;
        };
        let active = self.active.entry(scope.clone()).or_default();
        self.seen.insert(scope);
        let status = match action {
            "run" => {
                active.insert(test.clone());
                return events.push(TestEvent::Started(test));
            }
            "pass" => TestStatus::Passed,
            "skip" => TestStatus::Skipped,
            "fail" => TestStatus::Failed,
            _ => return,
        };
        active.remove(&test);
        let time = value["Elapsed"]
            .as_f64()
            .and_then(|n| Duration::try_from_secs_f64(n).ok());
        let place = self
            .places
            .remove(&test)
            .filter(|_| status == TestStatus::Failed);
        events.push(TestEvent::Finished(TestResult {
            test,
            status,
            time,
            place,
        }));
    }
    fn end(&mut self, _: Option<&str>, _: &mut Vec<TestEvent>) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RunConfig, TestRun, test_launch};

    #[test]
    fn opening_a_module_subtree_keeps_packages_distinct() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("go.mod"), "module example.com/m").unwrap();
        let root = dir.path().join("opened");
        for package in ["a", "b"] {
            std::fs::create_dir_all(root.join(package)).unwrap();
        }
        let mut cfg = RunConfig::new_project("id", "test");
        cfg.command = "go test ./...".into();
        let launch = test_launch(&cfg, &root).unwrap().unwrap();
        let mut parser = GoParser::new(&launch);
        let mut run = TestRun::new(&launch);
        let mut events = Vec::new();
        for package in ["a", "b"] {
            let line = serde_json::json!({"Package":format!("example.com/m/opened/{package}"),"Test":"TestSame","Action":"fail"});
            parser.line(&line.to_string(), Instant::now(), &mut events);
        }
        for event in events {
            run.apply(event)
        }
        assert_eq!(
            run.failed(),
            [
                TestId::new("a", ["TestSame"]),
                TestId::new("b", ["TestSame"])
            ]
        );
        let parts = launch.only(&run.failed()).unwrap().parts().unwrap();
        assert_eq!(parts.len(), 2);
        for (part, file) in parts.iter().zip(["./a", "./b"]) {
            assert_eq!(part.spec.args.last().unwrap(), file);
        }
    }
}
