use crate::model::{
    launch::has,
    parsing::{NodeParser, Paths, RunParser, clean},
};
use crate::{SourcePlace, TestEvent, TestId, TestLaunch, TestResult, TestStatus};
use serde_json::Value;
use std::time::{Duration, Instant};

impl NodeParser {
    pub(in crate::model::parsing) fn new(launch: &TestLaunch) -> Self {
        Self {
            paths: Paths::new(launch),
            filtered: has(
                &launch.arguments(),
                &[
                    "--test-name-pattern",
                    "--test-skip-pattern",
                    "--test-only",
                    "--test-shard",
                ],
            ),
            groups: Default::default(),
            scopes: Default::default(),
            complete: false,
        }
    }

    fn read(&mut self, data: Value, events: &mut Vec<TestEvent>) -> Option<()> {
        let kind = data["type"].as_str()?;
        if let Some(message) = data["message"].as_str() {
            if kind == "test:diagnostic"
                && let Some(n) = message.strip_prefix("tests ").and_then(|n| n.parse().ok())
            {
                self.complete = true;
                events.push(TestEvent::Planned(n));
            }
            events.push(TestEvent::Output(format!(
                "{}\n",
                message.trim_end_matches('\n')
            )));
            return Some(());
        }
        if kind == "test:summary" {
            self.complete = true;
            return Some(());
        }
        let scope = self.paths.scope(data["file"].as_str()?);
        let name = data["name"].as_str()?;
        let depth = usize::try_from(data["nesting"].as_u64()?).ok()?;
        let groups = self.groups.entry(scope.clone()).or_default();
        groups.truncate(depth);
        if kind == "test:start" {
            if groups.len() < 128 {
                groups.push(name.into())
            }
            return Some(());
        }
        if data["suite"] == true {
            if kind == "test:fail"
                && let Some(error) = data["error"].as_str()
            {
                events.push(TestEvent::Output(format!("{name}: {error}\n")));
            }
            return Some(());
        }
        let test = TestId::new(&scope, groups.iter().map(String::as_str).chain([name]));
        let skipped = ["skip", "todo"]
            .iter()
            .any(|key| !data[*key].is_null() && data[*key] != false);
        if self.filtered
            && data["skip"]
                .as_str()
                .is_some_and(|s| s.contains("does not match"))
        {
            return Some(());
        }
        let (status, sign) = if skipped {
            (TestStatus::Skipped, "↓")
        } else if kind == "test:pass" {
            (TestStatus::Passed, "✓")
        } else {
            (TestStatus::Failed, "✗")
        };
        let time = data["ms"]
            .as_f64()
            .and_then(|ms| Duration::try_from_secs_f64(ms / 1000.).ok());
        let mut place = None;
        events.push(TestEvent::Output(format!(
            "{sign} {}\n",
            test.path.join(" › ")
        )));
        if let Some(text) = data["error"].as_str() {
            place = self
                .paths
                .place(&clean(text, false), &self.paths.cwd, &scope);
            events.push(TestEvent::Output(format!("{text}\n")));
            events.push(TestEvent::TestOutput {
                test: test.clone(),
                text: format!("{text}\n"),
            });
        }
        let number = |key: &str| u32::try_from(data[key].as_u64()?).ok();
        if place.is_none()
            && let Some(line) = number("line")
        {
            place = Some(SourcePlace {
                path: self.paths.root.join(&scope),
                line: Some(line),
                column: number("column"),
            });
        }
        self.scopes.insert(scope);
        events.push(TestEvent::Finished(TestResult {
            test,
            status,
            time,
            place,
        }));
        Some(())
    }
}

impl RunParser for NodeParser {
    fn line(&mut self, line: &str, _: Instant, events: &mut Vec<TestEvent>) {
        if let Some(data) = line
            .strip_prefix("flux-node ")
            .and_then(|s| serde_json::from_str(s).ok())
            && self.read(data, events).is_some()
        {
            return;
        }
        events.push(TestEvent::Output(format!("{line}\n")));
    }

    fn end(&mut self, _: Option<&str>, events: &mut Vec<TestEvent>) {
        if self.complete && !self.filtered {
            events.extend(self.scopes.drain().map(TestEvent::Whole))
        }
    }
}
