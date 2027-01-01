//! What a command of Python runs.

use crate::model::launching::{is_python, program_name};

/// Keys of the interpreter with a value after them.
const WITH_VALUE: &[&str] = &["-W", "-X", "--check-hash-based-pycs"];

/// Keys of what runs a program in the project's environment, with a value after them.
const RUN_WITH_VALUE: &[&str] = &[
    "--with",
    "--with-editable",
    "--with-requirements",
    "--python",
    "-p",
    "--extra",
    "--group",
    "--no-group",
    "--only-group",
    "--no-extra",
    "--env-file",
    "--project",
    "--directory",
    "--index",
    "--index-url",
    "--default-index",
    "--cache-dir",
    "--config-file",
    "--package",
    "-w",
    "-C",
    "-P",
    "--venv",
];

/// Where among the interpreter's arguments its program is, and whether it is a module (`-m`). None
/// — it only reads what is typed, or runs a line of code.
pub(crate) fn python_target(args: &[String]) -> Option<(usize, bool)> {
    let mut at = 0;
    while let Some(arg) = args.get(at) {
        match arg.as_str() {
            "-m" => return args.get(at + 1).map(|_| (at + 1, true)),
            "-" => return None,
            key if WITH_VALUE.contains(&key) => at += 2,
            // `-c code`, and `-Bc code`.
            key if key.starts_with('-') && !key.starts_with("--") && key.ends_with('c') => {
                return None;
            }
            "--help" | "--version" | "-h" | "-V" => return None,
            key if key.starts_with('-') => at += 1,
            _ => return Some((at, false)),
        }
    }
    None
}

/// Where the command that `uv run`, `poetry run` and the like run begins, and whether it is a
/// module (`uv run -m app`).
pub(crate) fn command_inside(args: &[String]) -> Option<(usize, bool)> {
    let mut at = 1;
    while let Some(arg) = args.get(at) {
        match arg.as_str() {
            "--" => return args.get(at + 1).map(|_| (at + 1, false)),
            "-m" | "--module" => return args.get(at + 1).map(|_| (at + 1, true)),
            key if RUN_WITH_VALUE.contains(&key) => at += 2,
            key if key.starts_with('-') => at += 1,
            _ => return Some((at, false)),
        }
    }
    None
}

/// The interpreter a script names in its first line; an installer writes a long path, or one with
/// spaces, into the line after `#!/bin/sh`.
pub(crate) fn script_interpreter(text: &str) -> Option<String> {
    let mut lines = text.lines();
    let first = lines.next()?.strip_prefix("#!")?.trim();
    let python = |words: Vec<String>| {
        let mut words = words.into_iter();
        words.find(|word| is_python(program_name(word)))
    };
    if first.ends_with("/sh") {
        let exec = lines.next()?.trim();
        let words = flux_run::split_command_line(exec.strip_prefix("'''exec' ")?).ok()?;
        return python(vec![words.0]);
    }
    // A path with a space in a line of its own: Windows and macOS allow it, and pip has written it.
    if first.contains(' ') && is_python(program_name(first)) {
        return Some(
            first
                .strip_prefix("/usr/bin/env ")
                .unwrap_or(first)
                .to_string(),
        );
    }
    python(first.split_whitespace().map(String::from).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(text: &str) -> Vec<String> {
        text.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn the_program_is_found_among_the_keys() {
        for (args, target) in [
            ("main.py --port 80", Some((0, false))),
            ("-u -X dev main.py", Some((3, false))),
            ("-W ignore -m app.server -m", Some((3, true))),
            ("-3.11 main.py", Some((1, false))),
            ("-c print(1)", None),
            ("-Bc print(1)", None),
            ("-", None),
            ("-m", None),
            ("", None),
        ] {
            assert_eq!(python_target(&words(args)), target, "{args}");
        }
        for (args, target) in [
            ("run main.py", Some((1, false))),
            ("run --with rich --python 3.12 pytest -x", Some((5, false))),
            ("run --no-sync -- flask run", Some((3, false))),
            ("run -m app", Some((2, true))),
            ("run --python 3.12", None),
        ] {
            assert_eq!(command_inside(&words(args)), target, "{args}");
        }
    }

    #[test]
    fn a_script_names_its_interpreter() {
        for (text, interpreter) in [
            (
                "#!/p/.venv/bin/python3.12\nimport re",
                Some("/p/.venv/bin/python3.12"),
            ),
            ("#!/usr/bin/env python3\n", Some("python3")),
            ("#!/usr/bin/env -S python3 -u\n", Some("python3")),
            (
                "#!/my project/.venv/bin/python\n",
                Some("/my project/.venv/bin/python"),
            ),
            (
                "#!/bin/sh\n'''exec' \"/my project/.venv/bin/python\" \"$0\" \"$@\"\n' '''\n",
                Some("/my project/.venv/bin/python"),
            ),
            (
                "#!/bin/sh\n'''exec' /long/bin/python3 \"$0\" \"$@\"\n",
                Some("/long/bin/python3"),
            ),
            ("#!/bin/bash\necho", None),
            ("#!/usr/bin/env node\n", None),
            ("import sys\n", None),
            ("", None),
        ] {
            assert_eq!(script_interpreter(text).as_deref(), interpreter, "{text}");
        }
    }
}
