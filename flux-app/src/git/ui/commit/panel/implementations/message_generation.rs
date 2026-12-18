//! Generating a commit message with Claude: the request, the diff, the answer.

use std::path::Path;

use flux_git::FileStatus;

use crate::git::ui::commit::panel::MessageFile;

/// What the commit message's request shows Claude: the diff up to this size, then only the names
/// of the rest.
const MESSAGE_DIFF_LIMIT: usize = 40_000;

/// Lines of context around a change in the diff Claude reads (as `git diff`).
const DIFF_CONTEXT: u32 = 3;

pub(in crate::git::ui::commit::panel) fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// The request for a commit message: the style of the recent subjects, the changed files, their
/// diff — up to [`MESSAGE_DIFF_LIMIT`], then only the names of the rest.
pub(crate) fn message_prompt(files: &[MessageFile], subjects: &[String]) -> String {
    let mut prompt = String::from(
        "Write the commit message for the changes below. Follow the style of the repository's \
         recent commits: the same language, the same format of the subject line, the same level \
         of detail. Reply with the commit message only: no explanations, no quotes, no code \
         fences.\n\n",
    );
    if subjects.is_empty() {
        prompt.push_str("The repository has no commits yet.\n\n");
    } else {
        prompt.push_str("Recent commits:\n");
        for subject in subjects {
            let line = subject.lines().next().unwrap_or_default().trim();
            prompt.push_str(&format!("- {line}\n"));
        }
        prompt.push('\n');
    }
    prompt.push_str("Changed files:\n");
    for file in files {
        prompt.push_str(&format!(
            "{} {}\n",
            status_letter(file.status),
            file.relative
        ));
    }
    prompt.push_str("\nDiff:\n");
    let mut size = 0;
    let mut left_out = 0;
    for file in files {
        let diff = unified_diff(&file.relative, &file.old, &file.new);
        if size + diff.len() > MESSAGE_DIFF_LIMIT {
            left_out += 1;
            continue;
        }
        size += diff.len();
        prompt.push_str(&diff);
    }
    if left_out > 0 {
        prompt.push_str(&format!(
            "\n(The diff of {left_out} more file(s) is left out: too long.)\n"
        ));
    }
    prompt
}

/// The letter of `git status --short` for a change.
fn status_letter(status: FileStatus) -> char {
    match status {
        FileStatus::Added | FileStatus::Untracked => 'A',
        FileStatus::Deleted => 'D',
        FileStatus::Renamed => 'R',
        _ => 'M',
    }
}

/// A `git diff`-like text of one file: `--- a/…`, `+++ b/…` and the changed blocks with
/// [`DIFF_CONTEXT`] lines around them (blocks closer than that share their context). Compared
/// without `\r`.
pub(crate) fn unified_diff(relative: &str, old: &str, new: &str) -> String {
    let old = old.replace("\r\n", "\n");
    let new = new.replace("\r\n", "\n");
    let hunks = flux_git::diff_lines(&old, &new);
    if hunks.is_empty() {
        return String::new();
    }
    let old_lines: Vec<&str> = old.split_inclusive('\n').collect();
    let new_lines: Vec<&str> = new.split_inclusive('\n').collect();
    let mut out = format!("--- a/{relative}\n+++ b/{relative}\n");
    let line = |out: &mut String, mark: char, text: &str| {
        out.push(mark);
        out.push_str(text);
        if !text.ends_with('\n') {
            out.push('\n');
        }
    };
    let mut start = 0;
    while start < hunks.len() {
        // The blocks sharing context with the first one.
        let mut end = start + 1;
        while end < hunks.len()
            && hunks[end].old.start.saturating_sub(hunks[end - 1].old.end) <= 2 * DIFF_CONTEXT
        {
            end += 1;
        }
        let (first, last) = (&hunks[start], &hunks[end - 1]);
        let old_from = first.old.start.saturating_sub(DIFF_CONTEXT);
        let old_to = (last.old.end + DIFF_CONTEXT).min(old_lines.len() as u32);
        let new_from = first.new.start - (first.old.start - old_from);
        let new_to = last.new.end + (old_to - last.old.end);
        out.push_str(&format!(
            "@@ -{},{} +{},{} @@\n",
            old_from + 1,
            old_to - old_from,
            new_from + 1,
            new_to - new_from
        ));
        let mut at = old_from;
        for hunk in &hunks[start..end] {
            for index in at..hunk.old.start {
                line(&mut out, ' ', old_lines[index as usize]);
            }
            for index in hunk.old.clone() {
                line(&mut out, '-', old_lines[index as usize]);
            }
            for index in hunk.new.clone() {
                line(&mut out, '+', new_lines[index as usize]);
            }
            at = hunk.old.end;
        }
        for index in at..old_to {
            line(&mut out, ' ', old_lines[index as usize]);
        }
        start = end;
    }
    out
}

/// Claude's answer as a message: without the code fence or the quotes it may wrap it in.
pub(crate) fn clean_message(answer: &str) -> String {
    let mut text = answer.trim();
    if let Some(rest) = text.strip_prefix("```") {
        // The fence's first line may name a language.
        text = rest.split_once('\n').map_or("", |(_, body)| body);
        text = text.trim_end().strip_suffix("```").unwrap_or(text);
    }
    let text = text.trim();
    let quoted = text.len() >= 2
        && ((text.starts_with('"') && text.ends_with('"'))
            || (text.starts_with('“') && text.ends_with('”')));
    let text = if quoted {
        &text[text.char_indices().nth(1).map_or(0, |(at, _)| at)
            ..text.char_indices().last().map_or(text.len(), |(at, _)| at)]
    } else {
        text
    };
    text.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_unified_diff_keeps_context_and_joins_close_blocks() {
        let old = "a\nb\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl\nm\nn\n";
        let new = "a\nB\nc\nd\ne\nf\ng\nh\ni\nj\nk\nl\nm\nn\nO\n";
        let diff = unified_diff("x.txt", old, new);
        assert_eq!(
            diff,
            "--- a/x.txt\n+++ b/x.txt\n\
             @@ -1,5 +1,5 @@\n a\n-b\n+B\n c\n d\n e\n\
             @@ -12,3 +12,4 @@\n l\n m\n n\n+O\n"
        );
        // Blocks closer than twice the context share one header.
        let joined = unified_diff("x.txt", "1\n2\n3\n4\n5\n", "1\nX\n3\n4\nY\n");
        assert_eq!(joined.matches("@@ -").count(), 1);
        assert_eq!(unified_diff("x.txt", "same\r\n", "same\n"), "");
        // A new file: everything added.
        assert_eq!(
            unified_diff("new.rs", "", "fn main() {}"),
            "--- a/new.rs\n+++ b/new.rs\n@@ -1,0 +1,1 @@\n+fn main() {}\n"
        );
    }

    #[test]
    fn the_message_request_follows_the_style_and_cuts_a_long_diff() {
        let files = vec![
            MessageFile {
                relative: "src/a.rs".into(),
                status: FileStatus::Modified,
                old: "let x = 1;\n".into(),
                new: "let x = 2;\n".into(),
            },
            MessageFile {
                relative: "big.txt".into(),
                status: FileStatus::Untracked,
                old: String::new(),
                new: "line\n".repeat(MESSAGE_DIFF_LIMIT / 4),
            },
        ];
        let subjects = vec![
            "Этап 9.1: Claude Code — чат\n\nBody".to_string(),
            "README: снимки".to_string(),
        ];
        let prompt = message_prompt(&files, &subjects);
        assert!(prompt.contains("- Этап 9.1: Claude Code — чат\n- README: снимки\n"));
        assert!(!prompt.contains("Body"));
        assert!(prompt.contains("M src/a.rs\nA big.txt\n"));
        assert!(prompt.contains("-let x = 1;\n+let x = 2;\n"));
        assert!(prompt.contains("The diff of 1 more file(s) is left out"));
        assert!(message_prompt(&files[..1], &[]).contains("no commits yet"));
    }

    #[test]
    fn claudes_answer_loses_its_fence_and_quotes() {
        assert_eq!(clean_message("  Fix login\n\nBody  "), "Fix login\n\nBody");
        assert_eq!(clean_message("```text\nFix login\n```"), "Fix login");
        assert_eq!(clean_message("```\nFix\n```\n"), "Fix");
        assert_eq!(clean_message("\"Fix login\""), "Fix login");
        assert_eq!(clean_message("“Исправить вход”"), "Исправить вход");
        assert_eq!(clean_message("```"), "");
    }
}
