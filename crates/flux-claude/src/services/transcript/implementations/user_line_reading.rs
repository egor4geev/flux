//! The user's lines of the conversation: what each is, the prompt among them and the prompt
//! as a title, the text inside tags and without terminal colors.

use flux_agent::types::ImageAttachment;
use serde_json::Value;

use crate::services::transcript::UserLine;

/// A title made of the first prompt is cut to this many characters.
const TITLE_CHARS: usize = 80;

/// A prompt as a title: one line, at most [`TITLE_CHARS`] characters.
pub(in crate::services::transcript) fn shorten(prompt: &str) -> String {
    let line = prompt.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= TITLE_CHARS {
        return line;
    }
    let cut: String = line.chars().take(TITLE_CHARS - 1).collect();
    format!("{}…", cut.trim_end())
}

/// The user's own prompt in a line of the conversation: not a command, a command's output, a tool
/// result, a notification of a background task or another injected message.
pub(in crate::services::transcript) fn first_prompt(line: &Value) -> Option<String> {
    match user_line(line)? {
        UserLine::Prompt { text, .. } if !text.is_empty() => Some(text),
        _ => None,
    }
}

/// Wrappers of messages the CLI puts in the conversation by itself.
const INJECTED: [&str; 6] = [
    "<task-notification>",
    "<local-command-caveat>",
    "<system-reminder>",
    "<user-memory-input>",
    "<scheduled-task",
    "<teammate-message",
];

pub(in crate::services::transcript) fn user_line(line: &Value) -> Option<UserLine> {
    if line["type"] != "user"
        || line["isSidechain"] == true
        || line["isMeta"] == true
        || line["isCompactSummary"] == true
        || line["isVisibleInTranscriptOnly"] == true
    {
        return None;
    }
    let content = &line["message"]["content"];
    let blocks: Vec<&Value> = match content {
        Value::Array(blocks) => blocks.iter().collect(),
        Value::String(_) => vec![content],
        _ => return None,
    };
    let texts: Vec<&str> = blocks
        .iter()
        .filter_map(|block| match block {
            Value::String(text) => Some(text.as_str()),
            block if block["type"] == "text" => block["text"].as_str(),
            _ => None,
        })
        .collect();
    let interrupted = texts
        .iter()
        .any(|text| text.starts_with("[Request interrupted by user"));
    if interrupted || blocks.iter().any(|block| block["type"] == "tool_result") {
        return Some(UserLine::Frame);
    }
    let text = texts.join("\n");
    let trimmed = text.trim();
    if INJECTED.iter().any(|tag| trimmed.starts_with(tag)) {
        return None;
    }
    if let Some(name) = tag(trimmed, "command-name") {
        let args = tag(trimmed, "command-args").unwrap_or_default();
        let name = if name.starts_with('/') {
            name
        } else {
            format!("/{name}")
        };
        return Some(UserLine::Command(
            format!("{name} {args}").trim_end().to_string(),
        ));
    }
    if let Some(command) = crate::shell::parse_input_record(trimmed) {
        return Some(UserLine::Shell(command));
    }
    if let Some((output, code)) = crate::shell::parse_output_record(trimmed) {
        return Some(UserLine::ShellOutput(strip_ansi(&output), code));
    }
    if trimmed.starts_with("<local-command-stdout>")
        || trimmed.starts_with("<local-command-stderr>")
    {
        let output = ["local-command-stdout", "local-command-stderr"]
            .iter()
            .filter_map(|name| tag(trimmed, name))
            .filter(|part| !part.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        return Some(UserLine::Output(strip_ansi(&output)));
    }
    let text = trimmed.to_string();
    let images = blocks
        .iter()
        .filter(|block| block["type"] == "image")
        .filter_map(|block| image(block))
        .collect();
    Some(UserLine::Prompt { text, images })
}

/// The text inside `<name>…</name>`.
pub(in crate::services::transcript) fn tag(text: &str, name: &str) -> Option<String> {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let start = text.find(&open)? + open.len();
    let end = text[start..]
        .find(&close)
        .map_or(text.len(), |end| start + end);
    Some(text[start..end].trim().to_string())
}

/// Terminal colors out of a command's output (`/cost` prints with escapes).
pub(in crate::services::transcript) fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for c in chars.by_ref() {
                    if c.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

/// A picture of the user's message: its bytes go to the picture cache (`picture_store`).
fn image(block: &Value) -> Option<ImageAttachment> {
    let source = &block["source"];
    let media_type = source["media_type"].as_str()?;
    let data = flux_agent::picture_store::from_base64(media_type, source["data"].as_str()?)?;
    Some(ImageAttachment {
        media_type: media_type.to_string(),
        data,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn prompts_titles_and_wrappers() {
        let user = |content: Value| json!({ "type": "user", "message": { "role": "user", "content": content } });
        assert_eq!(
            first_prompt(&user(json!("Fix the login"))).as_deref(),
            Some("Fix the login")
        );
        assert_eq!(
            first_prompt(&user(json!([{ "type": "text", "text": "  hi  " }]))).as_deref(),
            Some("hi")
        );
        assert_eq!(
            first_prompt(&user(json!("<command-name>/model</command-name>"))),
            None
        );
        assert_eq!(
            first_prompt(&user(json!("<task-notification>x</task-notification>"))),
            None
        );
        assert_eq!(
            first_prompt(&user(
                json!([{ "type": "tool_result", "tool_use_id": "t", "content": "ok" }])
            )),
            None
        );
        let mut meta = user(json!("caveat"));
        meta["isMeta"] = json!(true);
        assert_eq!(first_prompt(&meta), None);

        assert_eq!(shorten("one\n  two"), "one two");
        let long = "word ".repeat(40);
        let title = shorten(&long);
        assert!(title.ends_with('…') && title.chars().count() <= TITLE_CHARS);
        assert_eq!(
            strip_ansi("\u{1b}[1mTotal\u{1b}[22m: $0.10"),
            "Total: $0.10"
        );
    }
}
