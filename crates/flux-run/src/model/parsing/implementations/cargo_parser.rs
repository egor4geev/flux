use std::collections::HashMap;
use std::path::Path;
use std::time::Instant;

use flux_platform::path_style::canonicalize;

use crate::api::{TestEvent, TestId, TestResult, TestStatus};
use crate::model::parsing::{CargoParser, RunParser};

impl CargoParser {
    pub(in crate::model::parsing) fn new(root: &Path) -> Self {
        Self {
            root: canonicalize(root).unwrap_or_else(|_| root.to_path_buf()),
            programs: HashMap::new(),
            paths: None,
            serial: false,
            requested: None,
            started: None,
            failed: HashMap::new(),
            scope: String::new(),
            section: None,
        }
    }

    pub(in crate::model::parsing) fn for_launch(launch: &crate::TestLaunch) -> Self {
        let mut parser = Self::new(&launch.root);
        if let [test] = launch.tests.as_slice()
            && launch.spec.args.iter().any(|a| a == "--exact")
            && launch.spec.args.contains(&test.path.join("::"))
        {
            parser.requested = Some(test.clone());
        }
        parser.paths = Some(crate::model::parsing::Paths::new(launch));
        let args = &launch.spec.args;
        parser.serial = args.iter().any(|a| a == "--test-threads=1")
            || args.windows(2).any(|w| w == ["--test-threads", "1"]);
        parser
    }

    /// Cargo built something: a test program is remembered by its file name.
    fn built(&mut self, message: &str) {
        let Ok(message) = serde_json::from_str::<serde_json::Value>(message) else {
            return;
        };
        let target = &message["target"];
        let (Some(program), Some(source), Some(name)) = (
            message["executable"].as_str(),
            target["src_path"].as_str(),
            target["name"].as_str(),
        ) else {
            return;
        };
        let source = Path::new(source);
        let scope = source
            .strip_prefix(&self.root)
            .unwrap_or(source)
            .to_string_lossy()
            .replace('\\', "/");
        let title = match target["kind"][0].as_str() {
            Some("bin") => format!("{name} (bin)"),
            Some("test" | "bench" | "example") => scope.clone(),
            _ => name.replace('-', "_"),
        };
        self.programs
            .insert(file_name(program).into(), (scope, title));
    }

    /// `     Running unittests src/lib.rs (target/debug/deps/orbit-1a2b)`, `   Doc-tests orbit`:
    /// cargo lines its words up, tests that print the same don't.
    fn next_program(&mut self, line: &str, events: &mut Vec<TestEvent>) -> bool {
        let in_section = self.section.is_some();
        let doc_tests = line.strip_prefix("   Doc-tests ").filter(|_| !in_section);
        let (scope, title) = if let Some(name) = doc_tests {
            (format!("doc:{name}"), line.trim_start().to_string())
        } else {
            let program = line
                .strip_prefix("     Running ")
                .and_then(|rest| rest.strip_suffix(')'))
                .and_then(|rest| rest.rsplit_once(" ("));
            let Some((source, program)) = program else {
                return false;
            };
            match self.programs.get(file_name(program)) {
                Some(program) => program.clone(),
                // Words of the failed test, as far as anyone can tell.
                None if in_section => return false,
                // Cargo that tells nothing in JSON: only the path from the package is known.
                None => {
                    let source = source.strip_prefix("unittests ").unwrap_or(source);
                    (source.to_string(), source.to_string())
                }
            }
        };
        self.started = None;
        self.scope = scope.clone();
        self.section = None;
        events.push(TestEvent::Scope { scope, title });
        true
    }

    fn id(&self, name: &str) -> TestId {
        // A doc test's name is a place, not a way: `src/lib.rs - add (line 12)`.
        if self.scope.starts_with("doc:") {
            return TestId::new(self.scope.clone(), [name]);
        }
        TestId::new(self.scope.clone(), name.split("::").take(128))
    }

    /// `test parser::reads_a_pair ... ok`.
    fn result(&self, line: &str) -> Option<TestResult> {
        let (name, outcome) = line.strip_prefix("test ")?.rsplit_once(" ... ")?;
        let status = match outcome {
            "ok" => TestStatus::Passed,
            "FAILED" => TestStatus::Failed,
            other if other.starts_with("ignored") => TestStatus::Skipped,
            _ => return None,
        };
        let name = name.strip_suffix(" - should panic").unwrap_or(name);
        Some(TestResult {
            test: self.id(name),
            status,
            time: None,
            place: None,
        })
    }

    /// The part of the output about one failed test: `---- parser::reads stdout ----`. Whatever
    /// the lines in it look like, the test printed them.
    fn read_section(&mut self, line: &str, events: &mut Vec<TestEvent>) {
        let header = line
            .strip_prefix("---- ")
            .and_then(|rest| rest.strip_suffix(" stdout ----"));
        if let Some(name) = header {
            self.section = Some(self.id(name));
        } else if line == "failures:" || line.starts_with("test result: ") {
            self.section = None;
            if line.contains("; 0 filtered out") {
                events.push(TestEvent::Whole(self.scope.clone()));
            }
        } else if let Some(test) = &self.section {
            if let Some(paths) = &self.paths
                && line.contains("panicked at ")
                && let Some(place) = paths.place(line, &paths.cwd, &test.scope)
                && let Some(result) = self.failed.get_mut(test)
            {
                result.place = Some(place);
                events.push(TestEvent::Finished(result.clone()));
            }
            events.push(TestEvent::TestOutput {
                test: test.clone(),
                text: format!("{line}\n"),
            });
        }
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

impl RunParser for CargoParser {
    fn line(&mut self, line: &str, now: Instant, events: &mut Vec<TestEvent>) {
        if self.section.is_none() && line.starts_with("{\"reason\":") {
            return self.built(line);
        }
        events.push(TestEvent::Output(format!("{line}\n")));
        if self.next_program(line, events) {
            return;
        }
        if self.section.is_some() {
            return self.read_section(line, events);
        }
        let planned = line
            .strip_prefix("running ")
            .and_then(|rest| rest.split_once(" test"))
            .and_then(|(count, _)| count.parse().ok());
        if let Some(tests) = planned {
            self.started = (tests == 1 || self.serial).then_some(now);
            events.push(TestEvent::Planned(tests));
            if tests == 1
                && let Some(test) = &self.requested
                && test.scope == self.scope
                && !test.path.is_empty()
            {
                events.push(TestEvent::Started(test.clone()));
            }
        } else if let Some(mut result) = self.result(line) {
            // Stable libtest has no start line in parallel mode. Only a serial
            // harness gives a boundary between two consecutive tests.
            if result.status != TestStatus::Skipped {
                result.time = self
                    .started
                    .and_then(|start| now.checked_duration_since(start));
            }
            self.started = self.serial.then_some(now);
            if result.status == TestStatus::Failed {
                self.failed.insert(result.test.clone(), result.clone());
            }
            events.push(TestEvent::Finished(result));
        } else {
            self.read_section(line, events);
        }
    }

    fn end(&mut self, _: Option<&str>, _: &mut Vec<TestEvent>) {
        self.section = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OUTPUT: &str = r#"   Compiling orbit v0.2.0 (/w/orbit)
{"reason":"compiler-artifact","target":{"kind":["lib"],"name":"orbit-core","src_path":"/w/orbit/crates/core/src/lib.rs"},"executable":"/t/debug/deps/orbit_core-1a2b"}
{"reason":"compiler-artifact","target":{"kind":["test"],"name":"launch","src_path":"/w/orbit/tests/launch.rs"},"executable":"/t/debug/deps/launch-3c4d"}
     Running unittests src/lib.rs (/t/debug/deps/orbit_core-1a2b)

running 3 tests
test parser::tests::slow ... ignored, slow
test parser::tests::panics - should panic ... ok
test parser::tests::trims ... FAILED

failures:

---- parser::tests::trims stdout ----
test parser::tests::slow ... ok
     Running a check (of its own)
running 9 tests

thread 'parser::tests::trims' (1) panicked at crates/core/src/parser.rs:19:9:
assertion failed

failures:
    parser::tests::trims

test result: FAILED. 1 passed; 1 failed; 1 ignored; 0 measured; 0 filtered out
     Running tests/launch.rs (/t/debug/deps/launch-3c4d)

running 1 test
test lands ... ok
   Doc-tests orbit_core

running 1 test
test src/lib.rs - add (line 12) ... ok
"#;

    #[test]
    fn a_program_that_dies_in_its_report_leaves_the_next_one_alone() {
        let mut parser = CargoParser::new(Path::new("/w/orbit"));
        let mut events = Vec::new();
        let built = OUTPUT.lines().filter(|line| line.starts_with('{'));
        let died = [
            "---- parser::tests::trims stdout ----",
            "     Running tests/launch.rs (/t/debug/deps/launch-3c4d)",
            "test lands ... ok",
        ];
        for line in built.chain(died) {
            parser.line(line, Instant::now(), &mut events);
        }
        let landed = TestEvent::Finished(TestResult {
            test: TestId::new("tests/launch.rs", ["lands"]),
            status: TestStatus::Passed,
            time: None,
            place: None,
        });
        assert_eq!(events.last(), Some(&landed));
    }

    #[test]
    fn a_workspace_is_read_program_by_program() {
        let mut parser = CargoParser::new(Path::new("/w/orbit"));
        let mut events = Vec::new();
        for line in OUTPUT.lines() {
            parser.line(line, Instant::now(), &mut events);
        }
        parser.end(None, &mut events);
        let results: Vec<_> = events
            .iter()
            .filter_map(|event| match event {
                TestEvent::Finished(result) => Some((
                    result.test.scope.as_str(),
                    result.test.path.join("::"),
                    result.status,
                )),
                _ => None,
            })
            .collect();
        let lib = "crates/core/src/lib.rs";
        assert_eq!(
            results,
            [
                (lib, "parser::tests::slow".into(), TestStatus::Skipped),
                (lib, "parser::tests::panics".into(), TestStatus::Passed),
                (lib, "parser::tests::trims".into(), TestStatus::Failed),
                ("tests/launch.rs", "lands".into(), TestStatus::Passed),
                (
                    "doc:orbit_core",
                    "src/lib.rs - add (line 12)".into(),
                    TestStatus::Passed
                ),
            ]
        );
        assert!(events.contains(&TestEvent::Scope {
            scope: lib.into(),
            title: "orbit_core".into()
        }));
        // The others didn't say whether something was left out.
        let whole: Vec<_> = events
            .iter()
            .filter(|event| matches!(event, TestEvent::Whole(_)))
            .collect();
        assert_eq!(whole, [&TestEvent::Whole(lib.into())]);
        let failure: String = events
            .iter()
            .filter_map(|event| match event {
                TestEvent::TestOutput { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert!(failure.contains("parser.rs:19:9"), "{failure}");
        assert!(!failure.contains("test result"), "{failure}");
        // What the test printed is its output, whatever it looks like.
        assert!(
            failure.starts_with("test parser::tests::slow ... ok\n     Running a check"),
            "{failure}"
        );
        let planned: usize = events
            .iter()
            .filter_map(|event| match event {
                TestEvent::Planned(tests) => Some(tests),
                _ => None,
            })
            .sum();
        assert_eq!(planned, 5);
        // What cargo tells the programs isn't for people.
        let shown = events
            .iter()
            .any(|event| matches!(event, TestEvent::Output(text) if text.contains("reason")));
        assert!(!shown);
    }
}
