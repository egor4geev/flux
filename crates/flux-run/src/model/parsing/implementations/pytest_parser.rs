use crate::model::{
    launch::has,
    parsing::{Paths, PytestParser, RunParser, clean},
};
use crate::{TestEvent, TestId, TestLaunch, TestResult, TestStatus};
use std::time::{Duration, Instant};

impl PytestParser {
    pub(in crate::model::parsing) fn new(launch: &TestLaunch) -> Self {
        let args = launch.arguments();
        let args = if args.starts_with(&["-m".into(), "pytest".into()]) {
            &args[2..]
        } else {
            args.as_slice()
        };
        let filtered = has(
            args,
            &[
                "-k",
                "-m",
                "-x",
                "--maxfail",
                "--lf",
                "--last-failed",
                "--deselect",
            ],
        ) || args.iter().any(|a| {
            a.contains("::")
                || a.starts_with("-k")
                || a.strip_prefix('-')
                    .is_some_and(|s| s.contains('x') && s.chars().all(|c| "vsxql".contains(c)))
        });
        Self {
            paths: Paths::new(launch),
            filtered,
            rootdir: None,
            cases: Default::default(),
            scopes: Default::default(),
            planned: None,
        }
    }

    fn result(&mut self, line: &str) -> Option<TestResult> {
        let (node, status) = result_fields(line)?;
        let (file, id) = node.split_once(".py::")?;
        let status = match status {
            "FAILED" | "ERROR" => TestStatus::Failed,
            "PASSED" | "XPASS" => TestStatus::Passed,
            "SKIPPED" | "XFAIL" => TestStatus::Skipped,
            _ => return None,
        };
        let file = file.trim_start().trim_start_matches("./");
        let (class, name) = split_name(id);
        let scope = self.paths.scope(&format!("{file}.py"));
        let test = test_id(&scope, class, name);
        let module = file.replace(['/', '\\'], ".");
        let key = if class.is_empty() {
            module
        } else {
            format!("{module}.{}", class.replace("::", "."))
        };
        self.cases
            .entry(name.into())
            .or_default()
            .insert(key, test.clone());
        self.scopes.insert(scope);
        Some(TestResult {
            test,
            status,
            time: None,
            place: None,
        })
    }

    /// junit uses the root of pytest, whereas -v may use the working directory.
    /// Use the verbose identity where available, including inherited tests.
    fn report_case(&mut self, class: &str, name: &str) -> Option<TestId> {
        if class.is_empty() {
            return None;
        }
        let Some(candidates) = self.cases.get(name) else {
            return self.on_disk(class, name);
        };
        if let Some(exact) = candidates.get(class) {
            return Some(exact.clone());
        }
        let mut matched = candidates.iter().filter(|(key, _)| {
            let suffix = |a: &str, b: &str| {
                a.strip_suffix(b)
                    .is_some_and(|s| s.is_empty() || s.ends_with('.'))
            };
            suffix(key, class) || suffix(class, key)
        });
        let Some((_, test)) = matched.next() else {
            return self.on_disk(class, name);
        };
        matched.next().is_none().then(|| test.clone())
    }

    // A quiet run can have no verbose results. Split classname at an actual
    // module, not at a naming convention. JUnit's file can name a base class.
    fn on_disk(&mut self, class: &str, name: &str) -> Option<TestId> {
        if class.len() > 4096
            || class.contains(['/', '\\', ':'])
            || class.split('.').any(str::is_empty)
        {
            return None;
        }
        for folder in std::iter::once(self.paths.cwd.clone()).chain(self.rootdir.clone()) {
            let mut module = class;
            for _ in 0..128 {
                let path = folder.join(format!("{}.py", module.replace('.', "/")));
                if self.paths.existing(&path).is_some() {
                    let scope = self.paths.scope(path.to_str()?);
                    let classes = class[module.len()..]
                        .trim_start_matches('.')
                        .replace('.', "::");
                    return Some(test_id(&scope, &classes, name));
                }
                let Some((prefix, _)) = module.rsplit_once('.') else {
                    break;
                };
                module = prefix;
            }
        }
        None
    }

    fn junit(&mut self, case: &str, events: &mut Vec<TestEvent>) -> Option<()> {
        let (header, body) = case.split_once('>')?;
        let body = if header.ends_with('/') {
            ""
        } else {
            body.split_once("</testcase>")?.0
        };
        let class = attribute(header, "classname")?;
        let name = attribute(header, "name")?;
        let test = self.report_case(&class, &name);
        if test.is_none() {
            // Collection errors do not name a test. Neither do ambiguous suffixes.
            self.filtered = true;
        }
        let time = attribute(header, "time")
            .and_then(|s| s.parse().ok())
            .and_then(|n| Duration::try_from_secs_f64(n).ok());
        let mut place = None;
        let mut status = if body.contains("<skipped") {
            TestStatus::Skipped
        } else {
            TestStatus::Passed
        };
        for tag in ["failure", "error", "system-out", "system-err"] {
            let Some(section) = body.split_once(&format!("<{tag}")).map(|p| p.1) else {
                continue;
            };
            let (attrs, rest) = section.split_once('>')?;
            let text = if attrs.ends_with('/') {
                attribute(attrs, "message").unwrap_or_default()
            } else {
                decode(rest.split_once(&format!("</{tag}>"))?.0)
            };
            let text = clean(&text.replace("#x1B[", "\x1b["), false);
            let Some(test) = &test else {
                if !text.trim().is_empty() {
                    events.push(TestEvent::Output(format!("{name}\n{text}\n")))
                }
                continue;
            };
            if matches!(tag, "failure" | "error") {
                status = TestStatus::Failed;
                place = self.paths.place(&text, &self.paths.cwd, &test.scope);
            }
            if !text.trim().is_empty() {
                events.push(TestEvent::TestOutput {
                    test: test.clone(),
                    text: format!("{text}\n"),
                })
            }
        }
        let Some(test) = test else { return Some(()) };
        self.scopes.insert(test.scope.clone());
        events.push(TestEvent::Finished(TestResult {
            test,
            status,
            time,
            place,
        }));
        Some(())
    }
}

impl RunParser for PytestParser {
    fn line(&mut self, line: &str, _: Instant, events: &mut Vec<TestEvent>) {
        events.push(TestEvent::Output(format!("{line}\n")));
        if let Some(dir) = line.strip_prefix("rootdir: ") {
            let path = self.paths.cwd.join(dir.trim());
            if path.starts_with(&self.paths.canonical) || path.starts_with(&self.paths.root) {
                self.rootdir = Some(path);
            }
        } else if let Some((_, tail)) = line.split_once("collected ")
            && let Some(n) = tail.split_whitespace().next().and_then(|n| n.parse().ok())
        {
            self.filtered |= tail.contains("deselected");
            let n = tail
                .split_once(" selected")
                .and_then(|p| p.0.split_whitespace().last()?.parse().ok())
                .unwrap_or(n);
            self.planned = Some(n);
            events.push(TestEvent::Planned(n));
        } else if let Some(result) = self.result(line) {
            events.push(TestEvent::Finished(result))
        }
    }

    fn end(&mut self, report: Option<&str>, events: &mut Vec<TestEvent>) {
        let Some(report) = report.filter(|s| s.trim_end().ends_with("</testsuites>")) else {
            return;
        };
        let mut count = 0;
        for case in report.split("<testcase ").skip(1) {
            if self.junit(case, events).is_none() {
                return;
            }
            count += 1;
        }
        if !self.filtered && self.planned.is_none_or(|n| n == count) {
            events.extend(self.scopes.drain().map(TestEvent::Whole));
        }
    }
}

fn result_fields(line: &str) -> Option<(&str, &str)> {
    if let Some(worker) = line.trim().strip_prefix("[gw") {
        let (_, tail) = worker.split_once(']')?;
        let tail = tail.trim_start();
        let body = if tail.starts_with('[') {
            tail.split_once(']')?.1.trim_start()
        } else {
            tail
        };
        let (status, node) = body.split_once(' ')?;
        return Some((node.trim().split(" <- ").next()?, status));
    }
    ["PASSED", "FAILED", "ERROR", "SKIPPED", "XFAIL", "XPASS"]
        .into_iter()
        .filter_map(|s| {
            let (id, after) = line.rsplit_once(&format!(" {s}"))?;
            (after.is_empty() || after.starts_with(' ')).then_some((id, s))
        })
        .max_by_key(|(id, _)| id.len())
}

fn split_name(id: &str) -> (&str, &str) {
    let before = id.split('[').next().unwrap_or(id);
    before
        .rfind("::")
        .map_or(("", id), |i| (&id[..i], &id[i + 2..]))
}

fn test_id(scope: &str, class: &str, name: &str) -> TestId {
    let mut test = TestId::new(scope, class.split("::").filter(|p| !p.is_empty()).take(128));
    if let Some(i) = name.find('[') {
        test.path.extend([name[..i].into(), name[i..].into()]);
    } else {
        test.path.push(name.into())
    }
    test
}

// pytest's ElementTree writer emits double-quoted attributes and escaped text, never a DTD.
fn attribute(header: &str, key: &str) -> Option<String> {
    let full = format!(" {header}");
    let (_, value) = full.split_once(&format!(" {key}=\""))?;
    Some(decode(value.split_once('"')?.0))
}
fn decode(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((prefix, tail)) = rest.split_once('&') {
        out.push_str(prefix);
        let Some((name, after)) = tail.split_once(';') else {
            out.push('&');
            rest = tail;
            break;
        };
        match name {
            "amp" => out.push('&'),
            "lt" => out.push('<'),
            "gt" => out.push('>'),
            "quot" => out.push('"'),
            "apos" => out.push('\''),
            _ => {
                if let Some(c) = name
                    .strip_prefix('#')
                    .and_then(|n| n.parse().ok())
                    .and_then(char::from_u32)
                {
                    out.push(c)
                }
            }
        }
        rest = after;
    }
    out.push_str(rest);
    out
}
