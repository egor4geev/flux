use super::{
    locating::{locate_test, project_path},
    redaction::redact,
};
use crate::model::manifests::{read, relative};
use crate::{FailureSnapshot, TestId, TestRun};
use std::path::Path;

const LIMIT: usize = 8192;

fn clipped(text: &str, limit: usize) -> String {
    if text.len() <= limit {
        return text.into();
    }
    let half = limit.saturating_sub(5) / 2;
    format!(
        "{}\n…\n{}",
        &text[..text.floor_char_boundary(half)],
        &text[text.ceil_char_boundary(text.len() - half)..]
    )
}

/// The address of a file as a trace writes it: `file:///home/…`, `file:///C:/…`.
fn file_url(path: &str) -> String {
    let root = if path.starts_with('/') { "" } else { "/" };
    format!("file://{root}{path}")
}

/// Build the agent's context off the UI thread. Only read source files inside this project.
pub fn failure_snapshot(run: &TestRun, test: &TestId, root: &Path) -> FailureSnapshot {
    let clean = |text: &str| {
        let mut text = redact(text, &run.secrets);
        for path in flux_platform::path_style::canonicalize(root)
            .iter()
            .map(|p| p.as_path())
            .chain([root])
        {
            let prefix = path.to_string_lossy();
            let slashes = prefix.replace('\\', "/");
            text = text
                .replace(&format!("{}/", file_url(&slashes)), "")
                .replace(&format!("{prefix}{}", std::path::MAIN_SEPARATOR), "")
                .replace(&format!("{slashes}/"), "");
        }
        text
    };
    let mut file = test.scope.clone();
    let mut code = String::new();
    // Go reports a failing subtest and its parent. The useful trace is on the child.
    let detail = if run.test_output(test).is_none() {
        run.cases
            .iter()
            .find(|case| {
                test.contains(&case.id)
                    && run.status(&case.id) == Some(crate::TestStatus::Failed)
                    && !case.output.is_empty()
            })
            .map_or(test, |case| &case.id)
    } else {
        test
    };
    let place = run
        .place(detail)
        .cloned()
        .or_else(|| locate_test(root, detail));
    if let Some(place) = place
        && let Some(path) = project_path(root, &place.path)
        && let Some(name) = relative(root, &path)
    {
        file = name.clone();
        if let Some(n) = place.line {
            file.push_str(&format!(":{n}"));
            if let Some(source) = read(root, &name) {
                let source = redact(&source, &run.secrets);
                for (i, line) in source
                    .lines()
                    .enumerate()
                    .skip((n as usize).saturating_sub(3))
                    .take(5)
                {
                    code.push_str(&format!("\n{:>5} | {}", i + 1, clipped(line, 280)));
                }
            }
        }
    }
    let title = clipped(&clean(&run.group_label(test)), 768);
    let file = clipped(&redact(&file, &[]), 512);
    let command = clipped(&clean(&run.command), 1024);
    let mut text = format!("test: {title}\nfile: {file}\ncmd:  {command}\ndiff: ");
    let log = run.test_output(detail);
    let output = match log {
        Some(log) if log.inside_key => {
            clean(&format!("-----BEGIN PRIVATE KEY-----\n{}", log.text()))
        }
        Some(log) => clean(log.text()),
        None => String::new(),
    };
    let budget = LIMIT.saturating_sub(text.len() + code.len());
    if output.len() > budget {
        let important = output
            .lines()
            .filter(|s| {
                let s = s.trim_start();
                s.starts_with("at ")
                    || s.contains("panicked at")
                    || s.contains("Error")
                    || s.starts_with("assertion")
                    || s.starts_with("E   ")
            })
            .collect::<Vec<_>>()
            .join("\n");
        if !important.is_empty() {
            text.push_str(&clipped(&important, budget / 3));
            text.push('\n');
        }
    }
    text.push_str(&clipped(
        output.trim(),
        LIMIT.saturating_sub(text.len() + code.len()),
    ));
    text.push_str(&code);
    text.truncate(text.floor_char_boundary(LIMIT));
    FailureSnapshot {
        bytes: text.len(),
        text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RunConfig, TestEvent, test_launch};
    #[test]
    fn bounded_redacted_context_includes_the_declaration() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let source = "def test_sample():\n    password='sample key'\n    assert False\n";
        std::fs::write(root.join("test_x.py"), source).unwrap();
        let mut config = RunConfig::new_project("id", "test");
        config.command = "pytest --token=hidden".into();
        config.env.push(("K".into(), "private-value".into()));
        let mut run = TestRun::new(&test_launch(&config, root).unwrap().unwrap());
        let test = TestId::new("test_x.py", ["test_sample", "[ghp_fake0fake0fake0]"]);
        run.apply(TestEvent::TestOutput {
            test: test.clone(),
            text: format!(
                "AssertionError private-value\n{}\nat f (test_x.py:1:2)\n{}",
                "ю".repeat(9000),
                "sk-".to_owned() + &"tail".repeat(3000)
            ),
        });
        let snapshot = failure_snapshot(&run, &test, root);
        assert!(snapshot.bytes <= 8192);
        assert_eq!(snapshot.bytes, snapshot.text.len());
        for hidden in ["fake", "sample key", "hidden", "tail", "private-value"] {
            assert!(!snapshot.text.contains(hidden))
        }
        for shown in [
            "file: test_x.py:1",
            "assert False",
            "AssertionError",
            "at f (test_x.py:1:2)",
        ] {
            assert!(snapshot.text.contains(shown), "{shown}")
        }
        for scope in ["../test_x.py", "/tmp/test_x.py"] {
            assert!(locate_test(root, &TestId::new(scope, ["test_sample"])).is_none())
        }
    }
    #[test]
    fn short_settings_preserve_names_and_cut_logs_keep_the_failure() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::write(root.join("test_x.py"), "def test_x(): pass").unwrap();
        let mut cfg = RunConfig::new_project("id", "test");
        cfg.command = "pytest test_x.py".into();
        cfg.env = [
            ("CI", "1"),
            ("NODE_ENV", "test"),
            ("RUST_BACKTRACE", "1"),
            ("MY_TOKEN", "xyz"),
            ("OTHER", "long-value"),
        ]
        .map(|(k, v)| (k.into(), v.into()))
        .to_vec();
        let mut run = TestRun::new(&test_launch(&cfg, root).unwrap().unwrap());
        let id = TestId::new("test_x.py", ["test_x"]);
        let text = format!(
            "-----BEGIN PRIVATE KEY-----\n{}-----END PRIVATE KEY-----\nassert 1 == 2 xyz long-value\nat {}/test_x.py:1:2\n",
            "sensitive\n".repeat(30000),
            file_url(&root.to_string_lossy().replace('\\', "/"))
        );
        run.apply(TestEvent::TestOutput {
            test: id.clone(),
            text,
        });
        assert!(run.test_output(&id).unwrap().is_cut());
        let snapshot = failure_snapshot(&run, &id, root);
        for expected in [
            "file: test_x.py:1",
            "cmd:  pytest test_x.py",
            "assert 1 == 2",
            "at test_x.py:1:2",
        ] {
            assert!(snapshot.text.contains(expected), "{expected}")
        }
        for hidden in ["xyz", "long-value", "sensitive", "file://"] {
            assert!(!snapshot.text.contains(hidden));
            assert!(!format!("{run:?}").contains(hidden))
        }
    }
}
