//! The output as shown in the chat and as context text for an agent.

/// Maximum characters per stream handed to an agent as shell context.
pub const OUTPUT_LIMIT: usize = 30_000;

/// Appends decoded output, rewriting the current line on a bare `\r`.
pub fn append(shown: &mut String, text: &str) {
    let mut parts = text.split('\r');
    if let Some(first) = parts.next() {
        shown.push_str(first);
    }
    for part in parts {
        let line_start = shown.rfind('\n').map_or(0, |at| at + 1);
        shown.truncate(line_start);
        shown.push_str(part);
    }
}

/// Formats a shell command and its output as plain context text (used when an agent cannot
/// receive quiet shell context without starting a turn, such as ACP agents).
pub fn format_prompt_context(
    command: &str,
    stdout: &str,
    stderr: &str,
    exit_code: Option<i32>,
) -> String {
    let mut out = format!("Ran shell command: `{command}`\n");
    if let Some(code) = exit_code {
        out.push_str(&format!("Exit code: {code}\n"));
    }
    let stdout = cut(stdout.trim_end(), OUTPUT_LIMIT);
    if !stdout.is_empty() {
        out.push_str("Stdout:\n```\n");
        out.push_str(&stdout);
        out.push_str("\n```\n");
    }
    let stderr = cut(stderr.trim_end(), OUTPUT_LIMIT);
    if !stderr.is_empty() {
        out.push_str("Stderr:\n```\n");
        out.push_str(&stderr);
        out.push_str("\n```\n");
    }
    out
}

/// Truncates `text` from the middle if it exceeds `limit` characters.
pub fn cut(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_string();
    }
    let half = limit / 2;
    let head: String = text.chars().take(half).collect();
    let tail: String = text
        .chars()
        .rev()
        .take(limit - half)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("{head}\n… (output truncated) …\n{tail}")
}
