//! The texts of a Claude-style `Edit` / `MultiEdit` / `Write` input: the proposal, the text
//! after it, the text it reverts to, and the input rewritten for an accepted edit.

use std::fs;
use std::path::PathBuf;

use serde_json::{Value, json};

use crate::model::edits::EditProposal;

/// Tools whose permission request represents a file edit proposal.
pub fn is_edit_tool(tool: &str) -> bool {
    matches!(
        tool,
        "Edit" | "MultiEdit" | "Write" | "edit_file" | "write_file"
    )
}

/// Computes an edit proposal for a Claude-style `Edit` / `MultiEdit` / `Write` input.
pub fn proposal(tool: &str, input: &Value) -> Option<EditProposal> {
    let path = PathBuf::from(input["file_path"].as_str()?);
    let original = fs::read_to_string(&path).ok();
    let proposed = proposed_text(tool, input, original.as_deref());
    Some(EditProposal {
        path,
        original,
        proposed,
    })
}

/// Computes the resulting file text after applying a Claude-style edit input.
pub fn proposed_text(tool: &str, input: &Value, original: Option<&str>) -> Result<String, String> {
    match tool {
        "Write" => Ok(input["content"].as_str().unwrap_or("").to_string()),
        "Edit" => {
            let original = original.ok_or("The file doesn't exist")?;
            apply_edit(
                original,
                input["old_string"].as_str().unwrap_or(""),
                input["new_string"].as_str().unwrap_or(""),
                input["replace_all"].as_bool().unwrap_or(false),
            )
        }
        "MultiEdit" => {
            let mut text = original.ok_or("The file doesn't exist")?.to_string();
            for edit in input["edits"].as_array().into_iter().flatten() {
                text = apply_edit(
                    &text,
                    edit["old_string"].as_str().unwrap_or(""),
                    edit["new_string"].as_str().unwrap_or(""),
                    edit["replace_all"].as_bool().unwrap_or(false),
                )?;
            }
            Ok(text)
        }
        _ => Err(format!("{tool} is not an edit")),
    }
}

/// Undoes a single Claude-style `Edit` or `MultiEdit` when the file has changed elsewhere since.
pub fn reverted_text(tool: &str, input: &Value, current: &str) -> Result<String, String> {
    let edits: Vec<&Value> = match tool {
        "Edit" => vec![input],
        "MultiEdit" => input["edits"].as_array().into_iter().flatten().collect(),
        _ => return Err(format!("{tool} replaces the whole file")),
    };
    let mut text = current.to_string();
    for edit in edits.iter().rev() {
        if edit["replace_all"].as_bool().unwrap_or(false) {
            return Err("The edit replaced every occurrence".into());
        }
        let old = edit["old_string"].as_str().unwrap_or("");
        let new = edit["new_string"].as_str().unwrap_or("");
        if new.is_empty() {
            return Err("The edit removed text: there is nothing to find it by".into());
        }
        text = match text.matches(new).count() {
            1 => text.replacen(new, old, 1),
            0 => return Err("The edited text isn't in the file any more".into()),
            _ => return Err("The edited text occurs more than once".into()),
        };
    }
    Ok(text)
}

pub(in crate::model::edits) fn apply_edit(
    text: &str,
    old: &str,
    new: &str,
    replace_all: bool,
) -> Result<String, String> {
    if old.is_empty() {
        return Err("The edit has no text to replace".into());
    }
    match text.matches(old).count() {
        0 => Err("The text to replace isn't in the file any more".into()),
        1 => Ok(text.replacen(old, new, 1)),
        _ if replace_all => Ok(text.replace(old, new)),
        _ => Err("The text to replace occurs more than once".into()),
    }
}

/// Builds the `updatedInput` payload when the user modified a proposed Claude edit before accepting.
pub fn updated_input(
    tool: &str,
    input: &Value,
    original: Option<&str>,
    proposed: Option<&str>,
    text: &str,
) -> Value {
    if proposed == Some(text) {
        return input.clone();
    }
    let path = input["file_path"].clone();
    match (tool, original) {
        ("Edit" | "MultiEdit", Some(original)) if !original.is_empty() => {
            let mut changed = json!({
                "file_path": path,
                "old_string": original,
                "new_string": text,
                "replace_all": false,
            });
            if tool == "MultiEdit" {
                changed = json!({
                    "file_path": path,
                    "edits": [{ "old_string": original, "new_string": text, "replace_all": false }],
                });
            }
            changed
        }
        _ => json!({ "file_path": path, "content": text }),
    }
}
