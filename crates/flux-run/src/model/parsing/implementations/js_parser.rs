use crate::model::{
    launch::has,
    parsing::{JsParser, Paths, RunParser, clean},
};
use crate::{SourcePlace, TestEvent, TestId, TestLaunch, TestResult, TestRunner, TestStatus};
use serde_json::Value;
use std::time::{Duration, Instant};

impl JsParser {
    pub(in crate::model::parsing) fn new(launch: &TestLaunch) -> Self {
        let args = launch.arguments();
        let filtered = has(
            &args,
            &[
                "-t",
                "--testNamePattern",
                "--test-name-pattern",
                "--onlyFailures",
                "--bail",
            ],
        ) || args
            .iter()
            .any(|a| a.starts_with("-t") && !a.starts_with("--"));
        Self {
            paths: Paths::new(launch),
            filtered,
            asked: launch.tests.clone(),
            vitest: launch.runner == TestRunner::Vitest,
            suite: None,
            groups: vec![],
            failed_suites: false,
            error: None,
            located: false,
            broken: Default::default(),
        }
    }

    /// A filter leaves tests out as skipped ones: only a test the run was asked for is skipped by
    /// its own code.
    fn is_left_out(&self, test: &TestId) -> bool {
        self.filtered && !self.asked.iter().any(|asked| asked.contains(test))
    }

    /// Both reporters prepend a project label. Try complete filenames first,
    /// including paths with spaces, then the suffix after the label.
    fn verbose_scope(&mut self, field: &str) -> Option<String> {
        let mut candidate = field.trim();
        for _ in 0..16 {
            if candidate.len() > 4096 {
                return None;
            }
            let scope = self.paths.scope(candidate);
            if self.paths.existing(&self.paths.root.join(&scope)).is_some() {
                return Some(scope);
            }
            candidate = candidate.split_once(char::is_whitespace)?.1.trim_start();
        }
        None
    }

    /// Vitest reports a failed beforeAll in Failed Suites even if the same
    /// file also has failed assertions. Its JSON then says only "skipped".
    fn suite_line(&mut self, line: &str, events: &mut Vec<TestEvent>) {
        let trim = line.trim();
        if trim.starts_with('⎯') {
            self.error = None;
            if trim.contains("Failed Suites") || trim.contains("Failed Tests") {
                self.failed_suites = trim.contains("Failed Suites");
            }
        }
        if !self.failed_suites {
            return;
        }
        if let Some(header) = trim.strip_prefix("FAIL ") {
            let file = header
                .split(" > ")
                .next()
                .unwrap_or(header)
                .split(" [ ")
                .next()
                .unwrap_or(header);
            self.located = false;
            self.error = self
                .verbose_scope(file)
                .map(|scope| TestId::new(scope, [""; 0]));
            if let Some(test) = &self.error {
                self.broken.insert(test.scope.clone());
                events.push(TestEvent::Finished(TestResult {
                    test: test.clone(),
                    status: TestStatus::Failed,
                    time: None,
                    place: None,
                }));
            }
        }
        if let Some(test) = &self.error {
            if !self.located
                && let Some(place) = self.paths.place(line, &self.paths.cwd, &test.scope)
                && self.paths.existing(&place.path).is_some()
            {
                self.located = true;
                events.push(TestEvent::Finished(TestResult {
                    test: test.clone(),
                    status: TestStatus::Failed,
                    time: None,
                    place: Some(place),
                }));
            }
            events.push(TestEvent::TestOutput {
                test: test.clone(),
                text: format!("{line}\n"),
            });
        }
    }

    fn verbose(&mut self, line: &str) -> Option<(TestId, TestStatus)> {
        let trim = line.trim_start();
        if !self.vitest {
            if let Some(file) = trim
                .strip_prefix("FAIL ")
                .or_else(|| trim.strip_prefix("PASS "))
            {
                self.suite = self.verbose_scope(without_time(file.trim()));
                self.groups.clear();
                return None;
            }
            if let Some(name) = trim.strip_prefix("● ") {
                let scope = self.suite.as_ref()?;
                if name == "Test suite failed to run" {
                    return None;
                }
                return Some((
                    TestId::new(scope, name.split(" › ").take(128)),
                    TestStatus::Failed,
                ));
            }
            if line.is_empty() || !line.starts_with("  ") {
                self.suite = None;
                return None;
            }
            self.suite.as_ref()?;
        }
        let depth = (line.len() - trim.len()).saturating_sub(2) / 2;
        let (sign, rest) = trim.split_once(' ').unwrap_or((trim, ""));
        let status = match sign {
            "✓" | "✔" => TestStatus::Passed,
            "×" | "✕" | "✗" | "✖" => TestStatus::Failed,
            "↓" | "○" | "↷" => TestStatus::Skipped,
            _ => {
                if !self.vitest && depth <= self.groups.len() && depth < 128 {
                    self.groups.truncate(depth);
                    self.groups.push(trim.into());
                }
                return None;
            }
        };
        let test = self.named(depth, rest)?;
        let left_out = status == TestStatus::Skipped && self.is_left_out(&test);
        (!left_out).then_some((test, status))
    }

    /// The test a line of the verbose reporter is about: `rest` follows the sign of its status.
    fn named(&mut self, depth: usize, rest: &str) -> Option<TestId> {
        if self.vitest {
            let (file, name) = rest.split_once(" > ")?;
            let name = name
                .rsplit_once(' ')
                .filter(|(_, ms)| {
                    ms.strip_suffix("ms")
                        .is_some_and(|s| s.parse::<f64>().is_ok())
                })
                .map_or(name, |p| p.0);
            let scope = self.verbose_scope(file)?;
            Some(TestId::new(scope, name.split(" > ").take(128)))
        } else {
            self.groups.truncate(depth);
            let name = without_time(rest.strip_prefix("skipped ").unwrap_or(rest));
            let groups = self.groups.iter().map(String::as_str);
            Some(TestId::new(self.suite.as_ref()?, groups.chain([name])))
        }
    }

    fn assertion(&self, scope: &str, value: &Value, events: &mut Vec<TestEvent>) -> Option<()> {
        let status = match value["status"].as_str()? {
            "passed" => TestStatus::Passed,
            "failed" => TestStatus::Failed,
            "skipped" | "pending" | "todo" | "disabled" => TestStatus::Skipped,
            _ => return None,
        };
        let groups = value["ancestorTitles"]
            .as_array()?
            .iter()
            .filter_map(Value::as_str)
            .take(128);
        let test = TestId::new(scope, groups.chain([value["title"].as_str()?]));
        if status == TestStatus::Skipped && self.is_left_out(&test) {
            return None;
        }
        let time = value["duration"]
            .as_f64()
            .and_then(|ms| Duration::try_from_secs_f64(ms / 1000.).ok());
        let mut place = None;
        for text in value["failureMessages"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            place = place.or_else(|| {
                self.paths
                    .place(&clean(text, false), &self.paths.cwd, scope)
            });
            events.push(TestEvent::TestOutput {
                test: test.clone(),
                text: format!("{text}\n"),
            });
        }
        let loc = &value["location"];
        let number = |key: &str| u32::try_from(loc[key].as_u64()?).ok();
        if place.is_none()
            && let Some(n) = number("line")
        {
            place = Some(SourcePlace {
                path: self.paths.root.join(scope),
                line: Some(n),
                column: number("column"),
            });
        }
        events.push(TestEvent::Finished(TestResult {
            test,
            status,
            time,
            place,
        }));
        Some(())
    }
}

fn without_time(name: &str) -> &str {
    name.rsplit_once(" (")
        .filter(|(_, s)| s.ends_with(" ms)") || s.ends_with(" s)"))
        .map_or(name, |p| p.0)
}

impl RunParser for JsParser {
    fn line(&mut self, line: &str, _: Instant, events: &mut Vec<TestEvent>) {
        events.push(TestEvent::Output(format!("{line}\n")));
        if self.vitest {
            self.suite_line(line, events)
        }
        if let Some((test, status)) = self.verbose(line) {
            events.push(TestEvent::Finished(TestResult {
                test,
                status,
                time: None,
                place: None,
            }));
        }
    }

    fn end(&mut self, report: Option<&str>, events: &mut Vec<TestEvent>) {
        let Some(report) = report.and_then(|s| serde_json::from_str::<Value>(s).ok()) else {
            return;
        };
        let whole = !self.filtered && report["wasInterrupted"] != true;
        let mut known = std::collections::HashSet::new();
        for suite in report["testResults"].as_array().into_iter().flatten() {
            let (Some(file), Some(cases)) =
                (suite["name"].as_str(), suite["assertionResults"].as_array())
            else {
                continue;
            };
            let scope = self.paths.scope(file);
            for case in cases {
                if self.assertion(&scope, case, events).is_some()
                    && let Some(TestEvent::Finished(result)) = events.last()
                {
                    known.insert(result.test.clone());
                }
            }
            let suite_failure =
                suite["status"] == "failed" && !cases.iter().any(|case| case["status"] == "failed");
            if suite_failure && !self.broken.contains(&scope) {
                let test = TestId::new(&scope, [""; 0]);
                let message = suite["message"].as_str().unwrap_or_default();
                let place = self
                    .paths
                    .place(&clean(message, false), &self.paths.cwd, &scope);
                events.push(TestEvent::TestOutput {
                    test: test.clone(),
                    text: format!("{message}\n"),
                });
                events.push(TestEvent::Finished(TestResult {
                    test,
                    status: TestStatus::Failed,
                    time: None,
                    place,
                }));
                self.broken.insert(scope.clone());
            }
            if whole && !cases.is_empty() && !self.broken.contains(&scope) {
                events.push(TestEvent::Whole(scope))
            }
        }
        if !known.is_empty() || !self.broken.is_empty() {
            events.push(TestEvent::Planned(known.len() + self.broken.len()))
        }
    }
}
