/// The info string of the fenced block that carries a proposed workflow in the builder chat.
pub(crate) const FLOW_BLOCK_LANG: &str = "flux-flow";

/// The body of the last complete ```flux-flow block in an assistant message, if any.
pub(crate) fn extract_flow_block(text: &str) -> Option<&str> {
    let opener = format!("```{FLOW_BLOCK_LANG}");
    let start = text.rfind(&opener)?;
    let after = &text[start + opener.len()..];
    let body_start = after.find('\n')? + 1;
    let body = &after[body_start..];
    let end = body.find("```")?;
    Some(body[..end].trim())
}

/// Extracts the last fenced ```json block, or falls back to the outermost `{ ... }` JSON object.
pub(in crate::flows::model::ai_builder) fn extract_json_object(raw: &str) -> Option<&str> {
    let mut search = raw;
    let mut fenced_blocks = Vec::new();
    while let Some(start) = search.find("```") {
        let after = &search[start + 3..];
        let Some(newline) = after.find('\n') else {
            break;
        };
        let lang = after[..newline].trim();
        let body = &after[newline + 1..];
        let Some(end) = body.find("```") else {
            break;
        };
        if lang.is_empty() || lang.eq_ignore_ascii_case("json") {
            fenced_blocks.push(body[..end].trim());
        }
        search = &body[end + 3..];
    }
    for block in fenced_blocks.into_iter().rev() {
        if block.starts_with('{') && block.ends_with('}') {
            return Some(block);
        }
    }
    let trimmed = raw.trim();
    let first = trimmed.find('{')?;
    let last = trimmed.rfind('}')?;
    (last > first).then_some(&trimmed[first..=last])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flow_block_is_found_only_when_complete() {
        let reply = "Вот вариант.\n```flux-flow\n{\"name\": \"A\"}\n```\n";
        assert_eq!(extract_flow_block(reply), Some("{\"name\": \"A\"}"));
        assert_eq!(extract_flow_block("```flux-flow\n{\"name\""), None);
        assert_eq!(extract_flow_block("```json\n{}\n```"), None);
        let two = "```flux-flow\n{\"v\": 1}\n```\nи\n```flux-flow\n{\"v\": 2}\n```";
        assert_eq!(extract_flow_block(two), Some("{\"v\": 2}"));
    }
}
