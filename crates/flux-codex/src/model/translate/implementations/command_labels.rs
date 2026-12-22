//! How a command reads: its shown text, its status line label, a read of the imagegen skill.

use std::path::Path;

/// What a command shows: the script of Codex's `<shell> -lc "<script>"` wrapper, as Codex shows it
/// itself (`printf 'ok\n' > done.txt`, not `/bin/zsh -lc "printf 'ok\\n' > done.txt"`); any
/// other command as it came.
pub(in crate::model::translate) fn display_command(command: &str) -> String {
    if let Some(argv) = shlex::split(command)
        && let [shell, flag, script] = argv.as_slice()
        && matches!(flag.as_str(), "-lc" | "-c")
        && matches!(
            Path::new(shell).file_name().and_then(|name| name.to_str()),
            Some("bash" | "zsh" | "sh")
        )
    {
        return script.clone();
    }
    command.to_string()
}

/// The status line's name for a running command: its first line (a script names its first
/// statement, "…" marks the rest) — the status row has room for one line.
pub(in crate::model::translate) fn command_activity_label(command: &str) -> String {
    let mut lines = command
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty());
    match (lines.next(), lines.next()) {
        (None, _) => "Command".into(),
        (Some(first), None) => truncate_chars(first, 48),
        (Some(first), Some(_)) => format!("{}…", truncate_chars(first, 48).trim_end_matches('…')),
    }
}

pub(in crate::model::translate) fn reads_imagegen_skill(command: &str) -> bool {
    !command.contains(['\n', '\r', ';', '|', '&', '<', '>', '$', '`'])
        && shlex::split(command).is_some_and(|argv| {
            matches!(argv.as_slice(), [program, path] if program == "cat"
                && path.ends_with("/.codex/skills/.system/imagegen/SKILL.md"))
        })
}

pub(in crate::model::translate) fn truncate_chars(text: &str, max_chars: usize) -> String {
    let mut chars = text.chars();
    let taken: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{taken}…")
    } else {
        taken
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_running_script_is_named_by_its_first_line() {
        assert_eq!(
            command_activity_label("ls\ncat counter.txt\ngit status --short"),
            "ls…"
        );
        assert_eq!(command_activity_label("\n  cargo test  \n"), "cargo test");
        assert_eq!(command_activity_label("   "), "Command");
        let long = "x".repeat(60);
        assert_eq!(
            command_activity_label(&format!("{long}\npwd")),
            format!("{}…", "x".repeat(48))
        );
    }

    #[test]
    fn a_shell_wrapped_command_shows_its_script() {
        assert_eq!(
            display_command(r#"/bin/zsh -lc "printf 'ok\\n' > done.txt && git log --oneline""#),
            r"printf 'ok\n' > done.txt && git log --oneline"
        );
        assert_eq!(display_command("bash -c 'cargo test'"), "cargo test");
        assert_eq!(display_command("git status"), "git status");
        assert_eq!(
            display_command("python3 -c 'print(1)'"),
            "python3 -c 'print(1)'"
        );
    }
}
