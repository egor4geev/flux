use std::path::{Path, PathBuf};

use flux_flow::FlowId;
use serde_json::Value;

/// Ensures an isolated, empty working directory `<storage_dir>/sandbox/<flow_id>` exists for
/// tainted or global runs so the agent never inspects the user's open project files.
pub(crate) fn sandbox_dir_for_flow(
    storage_dir: &Path,
    flow_id: &FlowId,
) -> Result<PathBuf, String> {
    let dir = storage_dir.join("sandbox").join(flow_id.as_str());
    std::fs::create_dir_all(&dir).map_err(|err| {
        format!(
            "Failed to create flow sandbox folder {}: {err}",
            dir.display()
        )
    })?;
    Ok(dir)
}

/// Formats the final prompt sent to an automated agent turn, appending a strict branch-selection
/// footer only when `branches` is non-empty.
pub(crate) fn build_agent_prompt(prompt: &str, branches: &[String]) -> String {
    if branches.is_empty() {
        return prompt.to_string();
    }
    let choices = branches
        .iter()
        .map(|b| format!("\"{b}\""))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "{prompt}\n\nEnd your response with a fenced JSON block specifying the chosen branch from [{choices}]:\n```json\n{{\"branch\": \"<one of the allowed branches>\"}}\n```"
    )
}

/// Extracts an optional `chosen_branch` (validated against `allowed_branches`) and structured JSON
/// object from an assistant reply (either a fenced ```` ```json ```` block or a raw JSON object).
pub(crate) fn parse_agent_output(
    text: &str,
    allowed_branches: &[String],
) -> (Option<String>, Value) {
    let mut parsed_json = Value::Null;
    // Scan fenced ```json blocks from last to first so the final routing block wins.
    let mut search = text;
    let mut blocks = Vec::new();
    while let Some(start) = search.find("```json") {
        let after = &search[start + 7..];
        let body_start = after.find('\n').map_or(0, |i| i + 1);
        let rest = &after[body_start..];
        if let Some(end) = rest.find("```") {
            blocks.push(rest[..end].trim());
            search = &rest[end + 3..];
        } else {
            break;
        }
    }
    for block in blocks.into_iter().rev() {
        if let Ok(val) = serde_json::from_str::<Value>(block) {
            parsed_json = val;
            break;
        }
    }
    if parsed_json.is_null() {
        let trimmed = text.trim();
        if trimmed.starts_with('{')
            && trimmed.ends_with('}')
            && let Ok(val) = serde_json::from_str::<Value>(trimmed)
        {
            parsed_json = val;
        }
    }
    let chosen_branch = parsed_json
        .get("branch")
        .and_then(Value::as_str)
        .filter(|b| allowed_branches.is_empty() || allowed_branches.iter().any(|a| a == b))
        .map(str::to_string);
    (chosen_branch, parsed_json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_fenced_and_raw_branch_json_safely() {
        let allowed = vec!["reply".into(), "ignore".into()];
        let text = "Looks urgent.\n```json\n{\"branch\": \"reply\", \"confidence\": 0.9}\n```";
        let (branch, structured) = parse_agent_output(text, &allowed);
        assert_eq!(branch.as_deref(), Some("reply"));
        assert_eq!(structured["confidence"], 0.9);

        // Unknown branch is rejected even if JSON is valid.
        let bad = "```json\n{\"branch\": \"delete_everything\"}\n```";
        let (branch, _) = parse_agent_output(bad, &allowed);
        assert_eq!(branch, None);

        // Raw top-level JSON works too.
        let raw = r#"{"branch":"ignore"}"#;
        let (branch, _) = parse_agent_output(raw, &allowed);
        assert_eq!(branch.as_deref(), Some("ignore"));
    }

    #[test]
    fn sandbox_dir_isolates_per_flow_id() {
        let dir =
            std::env::temp_dir().join(format!("flux-flow-sandbox-test-{}", std::process::id()));
        let path = sandbox_dir_for_flow(&dir, &FlowId::from("telegram-responder")).unwrap();
        assert!(path.is_dir());
        assert_eq!(path, dir.join("sandbox").join("telegram-responder"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
