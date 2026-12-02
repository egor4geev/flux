//! `!` shell commands for Claude: shared process runner from [`flux_agent::shell`] plus Claude's
//! terminal-CLI XML record format (`<bash-input>`, `<bash-stdout>`, `<bash-stderr>`,
//! `<bash-exit-code>`).

pub use flux_agent::shell::{Decoder, OUTPUT_LIMIT, ShellCommand, ShellEvent, append, spawn};

/// The user's shell: `$SHELL` on Unix, Git Bash (or PowerShell fallback) on Windows so `!`
/// commands match Claude Code's own bash mode.
#[cfg(unix)]
pub fn user_shell() -> String {
    flux_agent::shell::user_shell()
}

#[cfg(windows)]
pub fn user_shell() -> String {
    match crate::cli::git_bash() {
        Some(bash) => bash.to_string_lossy().into_owned(),
        None => "powershell.exe".into(),
    }
}

/// The record of the command, as the terminal CLI writes it into the conversation.
pub fn input_record(command: &str) -> String {
    format!("<bash-input>{}</bash-input>", escape(command))
}

/// The record of what the command printed (each stream cut to [`OUTPUT_LIMIT`]) and its exit code
/// (none — it was stopped or ended by a signal).
pub fn output_record(stdout: &str, stderr: &str, code: Option<i32>) -> String {
    let mut record = format!(
        "<bash-stdout>{}</bash-stdout><bash-stderr>{}</bash-stderr>",
        escape(&cut(stdout.trim_end(), OUTPUT_LIMIT)),
        escape(&cut(stderr.trim_end(), OUTPUT_LIMIT)),
    );
    if let Some(code) = code {
        record.push_str(&format!("<bash-exit-code>{code}</bash-exit-code>"));
    }
    record
}

/// The command of a `<bash-input>` record.
pub fn parse_input_record(text: &str) -> Option<String> {
    let text = text.trim();
    if !text.starts_with("<bash-input>") {
        return None;
    }
    Some(unescape(&tag(text, "bash-input")?))
}

/// What a `<bash-stdout>` / `<bash-stderr>` record holds: the output (standard output, then
/// standard error) and the exit code when it's there.
pub fn parse_output_record(text: &str) -> Option<(String, Option<i32>)> {
    let text = text.trim();
    if !text.starts_with("<bash-stdout>") && !text.starts_with("<bash-stderr>") {
        return None;
    }
    let stdout = tag(text, "bash-stdout").unwrap_or_default();
    let stdout = tag(&stdout, "persisted-output").unwrap_or(stdout);
    let stderr = tag(text, "bash-stderr").unwrap_or_default();
    let output = [stdout, stderr]
        .into_iter()
        .map(|part| unescape(part.trim_end()))
        .filter(|part| !part.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    let code = tag(text, "bash-exit-code").and_then(|code| code.trim().parse().ok());
    Some((output, code))
}

fn tag(text: &str, name: &str) -> Option<String> {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let start = text.find(&open)? + open.len();
    let end = text[start..]
        .find(&close)
        .map_or(text.len(), |end| start + end);
    Some(text[start..end].to_string())
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn unescape(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// `text` within `limit` characters: its beginning and its end around a marker.
pub fn cut(text: &str, limit: usize) -> String {
    let count = text.chars().count();
    if count <= limit {
        return text.to_string();
    }
    let head = limit / 3;
    let tail = limit - head;
    let skipped = count - head - tail;
    let start: String = text.chars().take(head).collect();
    let end: String = text.chars().skip(count - tail).collect();
    format!("{start}\n… [{skipped} characters truncated] …\n{end}")
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::thread;
    use std::time::{Duration, Instant};

    use futures::StreamExt;
    use futures::executor::block_on;

    use super::*;

    fn sh() -> String {
        if cfg!(windows) {
            user_shell()
        } else {
            "/bin/sh".into()
        }
    }

    const STOPPED: Option<i32> = if cfg!(windows) { Some(1) } else { None };

    fn run(command: &str) -> (String, String, Option<i32>) {
        let cwd = std::env::temp_dir();
        let (_, events) = spawn(command, &cwd, &sh(), None).unwrap();
        let events: Vec<ShellEvent> = block_on(events.collect());
        let (mut stdout, mut stderr, mut code) = (String::new(), String::new(), None);
        for event in events {
            match event {
                ShellEvent::Stdout(text) => stdout.push_str(&text),
                ShellEvent::Stderr(text) => stderr.push_str(&text),
                ShellEvent::Exited { code: exit, .. } => code = exit,
            }
        }
        (stdout, stderr, code)
    }

    #[test]
    fn a_command_prints_and_exits() {
        let (stdout, stderr, code) = run("echo hello; echo oops >&2; exit 3");
        assert_eq!(stdout, "hello\n");
        assert_eq!(stderr, "oops\n");
        assert_eq!(code, Some(3));
    }

    #[test]
    fn a_missing_program_fails_in_the_shell() {
        let (_, stderr, code) = run("definitely-not-a-flux-command-42");
        assert!(stderr.contains("not found"), "{stderr}");
        assert_eq!(code, Some(127));
    }

    #[test]
    fn the_command_runs_in_its_folder_with_the_given_environment() {
        let dir = tempfile::tempdir().unwrap();
        let env = [("FLUX_SHELL_PROBE".to_string(), "42".to_string())];
        let pwd = if cfg!(windows) { "pwd -W" } else { "pwd" };
        let (_, events) = spawn(
            &format!("{pwd}; echo $FLUX_SHELL_PROBE"),
            dir.path(),
            &sh(),
            Some(&env),
        )
        .unwrap();
        let stdout: String = block_on(events.collect::<Vec<_>>())
            .into_iter()
            .filter_map(|event| match event {
                ShellEvent::Stdout(text) => Some(text),
                _ => None,
            })
            .collect();
        let real = dir.path().canonicalize().unwrap();
        if cfg!(windows) {
            let (folder, rest) = stdout.split_once('\n').unwrap();
            assert_eq!(Path::new(folder).canonicalize().unwrap(), real);
            assert_eq!(rest, "42\n");
        } else {
            assert_eq!(stdout, format!("{}\n42\n", real.display()));
        }
    }

    #[test]
    fn stop_ends_the_command_and_what_it_started() {
        let cwd = std::env::temp_dir();
        let started = Instant::now();
        let (command, mut events) =
            spawn("sleep 30 & sleep 30; echo never", &cwd, &sh(), None).unwrap();
        thread::sleep(Duration::from_millis(200));
        command.stop();
        let exited = block_on(async {
            while let Some(event) = events.next().await {
                if let ShellEvent::Exited { code, .. } = event {
                    return Some(code);
                }
            }
            None
        });
        assert_eq!(exited, Some(STOPPED), "ended by Stop");
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn the_decoder_drops_escapes_and_joins_split_characters() {
        let mut decoder = Decoder::default();
        let bytes = "\u{1b}[1;31mошибка\u{1b}[0m\r\n\u{1b}]0;title\u{7}ok\n".as_bytes();
        let mut text = String::new();
        for chunk in [&bytes[..9], &bytes[9..13], &bytes[13..24], &bytes[24..]] {
            text.push_str(&decoder.feed(chunk));
        }
        text.push_str(&decoder.finish());
        assert_eq!(text, "ошибка\nok\n");
    }

    #[test]
    fn a_carriage_return_rewrites_the_line() {
        let mut shown = String::from("build\n");
        let mut decoder = Decoder::default();
        for chunk in ["10%", "\r20%\r", "100%\ndone\n"] {
            append(&mut shown, &decoder.feed(chunk.as_bytes()));
        }
        assert_eq!(shown, "build\n100%\ndone\n");
    }

    #[test]
    fn records_read_back_as_written() {
        let input = input_record("grep '<a>' x && echo ok");
        assert_eq!(
            input,
            "<bash-input>grep '&lt;a&gt;' x &amp;&amp; echo ok</bash-input>"
        );
        assert_eq!(
            parse_input_record(&input).as_deref(),
            Some("grep '<a>' x && echo ok")
        );
        let output = output_record("a < b\n", "warning\n", Some(1));
        assert_eq!(
            output,
            "<bash-stdout>a &lt; b</bash-stdout><bash-stderr>warning</bash-stderr>\
             <bash-exit-code>1</bash-exit-code>"
        );
        assert_eq!(
            parse_output_record(&output),
            Some(("a < b\nwarning".into(), Some(1)))
        );
        assert_eq!(
            parse_output_record("<bash-stdout>hi</bash-stdout><bash-stderr></bash-stderr>"),
            Some(("hi".into(), None))
        );
    }

    #[test]
    fn long_output_keeps_its_beginning_and_end() {
        let text: String = (0..1000).map(|line| format!("line {line}\n")).collect();
        let cut = cut(&text, 300);
        assert!(cut.starts_with("line 0\n"));
        assert!(cut.ends_with("line 999\n"));
        assert!(cut.contains("characters truncated"));
        assert!(cut.chars().count() < 400);
    }
}
