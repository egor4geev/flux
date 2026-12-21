//! The fields of a tool's own result object that Flux keeps in memory.

use serde_json::Value;

/// The fields of a tool's own result object that Flux reads (release 0.9.0, step «heap»); the
/// rest — a Read's file text or base64 picture, a Write's whole content, an edit's old and new
/// strings — stays in the transcript on disk. A restored chat used to keep all of it
/// (≈ 0.4 MB per MB of a transcript, mostly pictures read as base64).
///
/// Readers: diff cards, rollback and the Commit changelist (`type`, `structuredPatch`,
/// `originalFile`, `filePath`); shell cards (`stdout`, `stderr`, `interrupted`); Read's lines
/// (`file.startLine`, `numLines`, `totalLines`, `filePath`); subagents (`agentId`, `status`,
/// `content` blocks, `totalToolUseCount`, `totalDurationMs`); plans (`plan`), web search
/// (`results`), web fetch (`result`), questions (`answers`), tasks (`task.id`).
/// Not an object (an error's text): nothing is read, `None`.
pub fn slim_tool_result(result: &Value) -> Option<Value> {
    const KEEP: &[&str] = &[
        "type",
        "structuredPatch",
        "originalFile",
        "filePath",
        "stdout",
        "stderr",
        "interrupted",
        "agentId",
        "status",
        "totalToolUseCount",
        "totalDurationMs",
        "plan",
        "results",
        "result",
        "answers",
        "task",
    ];
    const FILE_KEEP: &[&str] = &["filePath", "startLine", "numLines", "totalLines"];
    let object = result.as_object()?;
    let mut slim = serde_json::Map::new();
    for (key, value) in object {
        if KEEP.contains(&key.as_str()) {
            slim.insert(key.clone(), value.clone());
        } else if key == "content" && value.is_array() {
            // A subagent's text blocks (a Write's `content` is the whole file: dropped).
            slim.insert(key.clone(), value.clone());
        } else if key == "file"
            && let Some(file) = value.as_object()
        {
            let file: serde_json::Map<String, Value> = file
                .iter()
                .filter(|(key, _)| FILE_KEEP.contains(&key.as_str()))
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();
            slim.insert(key.clone(), Value::Object(file));
        }
    }
    Some(Value::Object(slim))
}
