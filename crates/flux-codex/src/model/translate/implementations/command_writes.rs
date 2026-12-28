//! Attribute only a literal redirection with known bytes. A project-wide change while waiting
//! for approval could equally be from another agent or the editor. Never interpret stdout.

use std::{fs, path::Path};

use flux_agent::FileDiff;
use serde_json::Value;

use crate::model::translate::display_command;

const MAX_BYTES: usize = 2 * 1024 * 1024;

/// Capture the before image and the exact expected after image while the command is pending.
/// Completion must still check that the latter actually appeared on disk.
pub(in crate::model::translate) fn pending_write(root: &Path, item: &Value) -> Option<FileDiff> {
    let script = display_command(item["command"].as_str()?);
    let (left, target) = script.split_once('>')?;
    let append = target.starts_with('>');
    let target = target.strip_prefix('>').unwrap_or(target).trim();
    if script.contains([
        '\n', '\r', ';', '|', '&', '<', '`', '$', '#', '*', '?', '[', ']', '(', ')', '{', '}', '~',
    ]) || target.contains('>')
        || !left.ends_with(char::is_whitespace)
    {
        return None;
    }
    let names = shlex::split(target)?;
    let [name] = names.as_slice() else {
        return None;
    };
    let cwd = item["cwd"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map_or(root, Path::new);
    let path = flux_agent::project_file(root, &cwd.join(name))?;
    let args = shlex::split(left)?;
    let bytes = match args.as_slice() {
        [cmd, value] if cmd == "echo" && !value.starts_with('-') && !value.contains('\\') => {
            format!("{value}\n")
        }
        [cmd, value] if cmd == "printf" && !value.starts_with('-') && !value.contains('%') => {
            let text = value.replace("\\n", "\n");
            if text.contains('\\') {
                return None;
            }
            text
        }
        [cmd, format, value] if cmd == "printf" => match format.as_str() {
            "%s" => value.clone(),
            "%s\\n" => format!("{value}\n"),
            _ => return None,
        },
        _ => return None,
    };
    let old_text = match path.metadata() {
        Ok(meta) if meta.is_file() && meta.len() <= MAX_BYTES as u64 => {
            Some(fs::read_to_string(&path).ok()?)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        _ => return None,
    };
    let mut new_text = if append {
        old_text.clone().unwrap_or_default()
    } else {
        String::new()
    };
    new_text.push_str(&bytes);
    if new_text.len() > MAX_BYTES
        || new_text.contains('\0')
        || old_text
            .as_ref()
            .is_some_and(|s| s.contains('\0') || *s == new_text)
    {
        return None;
    }
    Some(FileDiff {
        path,
        old_text,
        new_text,
    })
}
