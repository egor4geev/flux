use std::fs;
use std::io;
use std::path::Path;

use flux_run::{ConfigSource, RUN_CONFIG_REL_PATH, RunConfig};

use crate::run::model::toolbar::enums::editing_target::EditingTarget;
use crate::run::model::toolbar::structs::editor_snapshot::EditorSnapshot;

/// Maximum `.flux/run.toml` size read on the UI thread (1 MiB).
const MAX_RUN_TOML_BYTES: u64 = 1024 * 1024;

/// Reads `.flux/run.toml` safely once and parses `saved_project` from that exact snapshot.
pub(crate) fn load_editor_snapshot(root: &Path) -> EditorSnapshot {
    let auto_configs = flux_run::detect_project(root);
    let baseline_raw = match read_raw_config(root) {
        Ok(raw) => raw,
        Err(err) => {
            return EditorSnapshot {
                baseline_raw: None,
                saved_project: Vec::new(),
                auto_configs,
                load_error: Some(err),
            };
        }
    };
    let Some(raw) = baseline_raw.as_deref() else {
        return EditorSnapshot {
            baseline_raw: None,
            saved_project: Vec::new(),
            auto_configs,
            load_error: None,
        };
    };
    match flux_run::parse_toml(raw) {
        Ok(file) => EditorSnapshot {
            baseline_raw,
            saved_project: file.configs,
            auto_configs,
            load_error: None,
        },
        Err(err) => EditorSnapshot {
            baseline_raw,
            saved_project: Vec::new(),
            auto_configs,
            load_error: Some(err.to_string()),
        },
    }
}

/// Safely reads `.flux/run.toml` after verifying neither `.flux` nor `run.toml` is a symlink,
/// `run.toml` is a regular file (never a FIFO/device), and its size is bounded.
pub(crate) fn read_raw_config(root: &Path) -> Result<Option<String>, String> {
    let dir = root.join(".flux");
    if let Ok(meta) = fs::symlink_metadata(&dir)
        && meta.file_type().is_symlink()
    {
        return Err("Refusing to read through a .flux symlink".into());
    }
    let path = root.join(RUN_CONFIG_REL_PATH);
    let meta = match fs::symlink_metadata(&path) {
        Ok(meta) => meta,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(err.to_string()),
    };
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err("Expected a regular file".into());
    }
    if meta.len() > MAX_RUN_TOML_BYTES {
        return Err("File exceeds 1 MiB limit".into());
    }
    fs::read_to_string(&path)
        .map(Some)
        .map_err(|err| err.to_string())
}

/// Returns `Ok(())` only if `.flux/run.toml` on disk still matches `baseline_raw`.
pub(crate) fn verify_unchanged(root: &Path, baseline_raw: Option<&str>) -> Result<(), String> {
    let current = read_raw_config(root)?;
    if current.as_deref() != baseline_raw {
        return Err("conflict".into());
    }
    Ok(())
}

/// Formats `(command, args)` for a single-line input field using reversible shell quoting so
/// spaces and empty arguments survive a round-trip through `flux_run::split_command_line`.
pub(crate) fn format_command_for_input(command: &str, args: &[String]) -> String {
    if args.is_empty() {
        return command.to_string();
    }
    let mut parts = Vec::with_capacity(args.len() + 1);
    parts.push(quote_token(command));
    for arg in args {
        parts.push(quote_token(arg));
    }
    parts.join(" ")
}

fn quote_token(token: &str) -> String {
    if token.is_empty() {
        return "''".to_string();
    }
    shlex::try_quote(token)
        .map(|s| s.into_owned())
        .unwrap_or_else(|_| token.to_string())
}

/// Resolves the edited command text back into `(command, args)`:
/// - If the input was not modified from `orig_input` (captured after single-line `TextInput::set_text`),
///   preserves `(orig_command, orig_args)` verbatim including `\t`/`\n`.
/// - Otherwise validates shell-splitting round-trip so broken quotes are rejected before saving.
pub(crate) fn resolve_edited_command(
    input: &str,
    orig_input: &str,
    orig_command: &str,
    orig_args: &[String],
) -> Result<(String, Vec<String>), String> {
    let trimmed = input.trim();
    if trimmed == orig_input.trim() && !orig_command.trim().is_empty() {
        return Ok((orig_command.to_string(), orig_args.to_vec()));
    }
    flux_run::split_command_line(trimmed).map_err(|err| err.to_string())?;
    Ok((trimmed.to_string(), Vec::new()))
}

/// Preserves `orig_raw` (including `\t`/`\n`) when the single-line env value input was not edited.
pub(crate) fn resolve_edited_env_value(current: &str, orig_shown: &str, orig_raw: &str) -> String {
    if current == orig_shown {
        orig_raw.to_string()
    } else {
        current.to_string()
    }
}

/// Persists `draft` into `.flux/run.toml` after verifying the file was not modified externally.
/// Returns `(reloaded_all_configs, selected_project_id)`.
pub(crate) fn save_project_entry(
    root: &Path,
    baseline_raw: Option<&str>,
    saved_project: &[RunConfig],
    editing: EditingTarget,
    mut draft: RunConfig,
) -> Result<(Vec<RunConfig>, Option<String>), String> {
    verify_unchanged(root, baseline_raw)?;
    draft.source = ConfigSource::Project;
    draft.source_label = RUN_CONFIG_REL_PATH.into();
    let mut next_project = saved_project.to_vec();
    let saved_index = match editing {
        EditingTarget::SavedProject(idx) if idx < next_project.len() => {
            next_project[idx] = draft;
            idx
        }
        _ => {
            next_project.push(draft);
            next_project.len() - 1
        }
    };
    flux_run::save_project_file(root, &next_project).map_err(|err| err.to_string())?;
    let reloaded = flux_run::load_all(root);
    let expected_id = format!("proj-{}", saved_index + 1);
    let selected_id = reloaded
        .iter()
        .find(|c| c.id == expected_id)
        .map(|c| c.id.clone());
    Ok((reloaded, selected_id))
}

/// Deletes the saved project entry at `index` from `.flux/run.toml` after verifying no external edit.
pub(crate) fn delete_project_entry(
    root: &Path,
    baseline_raw: Option<&str>,
    saved_project: &[RunConfig],
    index: usize,
) -> Result<(Vec<RunConfig>, Option<String>), String> {
    verify_unchanged(root, baseline_raw)?;
    let mut next_project = saved_project.to_vec();
    if index < next_project.len() {
        next_project.remove(index);
    }
    flux_run::save_project_file(root, &next_project).map_err(|err| err.to_string())?;
    let reloaded = flux_run::load_all(root);
    let selected_id = reloaded.first().map(|c| c.id.clone());
    Ok((reloaded, selected_id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_run::RunKind;

    #[test]
    fn broken_toml_reports_load_error_and_blocks_silent_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let flux_dir = dir.path().join(".flux");
        fs::create_dir_all(&flux_dir).unwrap();
        let bad_toml = "[[run]\nname = \"broken\"\n";
        fs::write(flux_dir.join("run.toml"), bad_toml).unwrap();

        let snap = load_editor_snapshot(dir.path());
        assert!(snap.load_error.is_some());
        assert!(snap.saved_project.is_empty());
        assert_eq!(snap.baseline_raw.as_deref(), Some(bad_toml));
        assert_eq!(
            fs::read_to_string(flux_dir.join("run.toml")).unwrap(),
            bad_toml
        );
    }

    #[test]
    fn external_modification_causes_conflict_and_preserves_file() {
        let dir = tempfile::tempdir().unwrap();
        let mut initial = RunConfig::new_project("proj-1", "Original");
        initial.command = "cargo test".into();
        flux_run::save_project_file(dir.path(), &[initial]).unwrap();

        let snap = load_editor_snapshot(dir.path());
        assert!(snap.load_error.is_none());

        let external = "[[run]]\nname = \"External\"\nkind = \"app\"\ncommand = \"cargo run\"\n";
        fs::write(dir.path().join(RUN_CONFIG_REL_PATH), external).unwrap();

        let mut draft = RunConfig::new_project("proj-1", "Edited");
        draft.command = "cargo check".into();
        let err = save_project_entry(
            dir.path(),
            snap.baseline_raw.as_deref(),
            &snap.saved_project,
            EditingTarget::SavedProject(0),
            draft,
        )
        .unwrap_err();
        assert_eq!(err, "conflict");
        assert_eq!(
            fs::read_to_string(dir.path().join(RUN_CONFIG_REL_PATH)).unwrap(),
            external
        );

        let del_err = delete_project_entry(
            dir.path(),
            snap.baseline_raw.as_deref(),
            &snap.saved_project,
            0,
        )
        .unwrap_err();
        assert_eq!(del_err, "conflict");
    }

    #[test]
    fn command_and_args_with_spaces_and_empty_arg_round_trip() {
        let orig_cmd = "/Applications/My Tool/bin/tool";
        let orig_args = vec!["a b".to_string(), "".to_string(), "--flag".to_string()];
        let formatted = format_command_for_input(orig_cmd, &orig_args);

        let (cmd, args) =
            resolve_edited_command(&formatted, &formatted, orig_cmd, &orig_args).unwrap();
        assert_eq!(cmd, orig_cmd);
        assert_eq!(args, orig_args);

        let (parsed_prog, parsed_args) = flux_run::split_command_line(&formatted).unwrap();
        assert_eq!(parsed_prog, orig_cmd);
        assert_eq!(parsed_args, orig_args);
    }

    #[test]
    fn single_line_normalization_preserves_tabs_and_newlines_when_unchanged() {
        let orig_cmd = "tool";
        let orig_args = vec!["col1\tcol2".to_string(), "line1\nline2".to_string()];
        let formatted = format_command_for_input(orig_cmd, &orig_args);
        let shown = crate::base::input::single_line(&formatted);

        // Input untouched after TextInput::set_text preserves raw \t and \n in args.
        let (cmd, args) = resolve_edited_command(&shown, &shown, orig_cmd, &orig_args).unwrap();
        assert_eq!(cmd, orig_cmd);
        assert_eq!(args, orig_args);

        // Same for env value with \t and \n.
        let raw_env = "a\tb\nc";
        let shown_env = crate::base::input::single_line(raw_env);
        assert_eq!(
            resolve_edited_env_value(&shown_env, &shown_env, raw_env),
            raw_env
        );
        assert_eq!(
            resolve_edited_env_value("edited", &shown_env, raw_env),
            "edited"
        );
    }

    #[test]
    fn saving_duplicate_names_selects_saved_index_without_polluting_empty_drafts() {
        let dir = tempfile::tempdir().unwrap();
        let snap = load_editor_snapshot(dir.path());
        assert!(snap.saved_project.is_empty());

        let mut first = RunConfig::new_project("", "Same Name");
        first.kind = RunKind::App;
        first.command = "cargo run".into();
        let (all1, sel1) = save_project_entry(
            dir.path(),
            snap.baseline_raw.as_deref(),
            &snap.saved_project,
            EditingTarget::NewDraft,
            first,
        )
        .unwrap();
        assert_eq!(all1.len(), 1);
        assert_eq!(sel1.as_deref(), Some("proj-1"));

        let snap2 = load_editor_snapshot(dir.path());
        let mut second = RunConfig::new_project("", "Same Name");
        second.kind = RunKind::Test;
        second.command = "cargo test".into();
        let (all2, sel2) = save_project_entry(
            dir.path(),
            snap2.baseline_raw.as_deref(),
            &snap2.saved_project,
            EditingTarget::NewDraft,
            second,
        )
        .unwrap();
        assert_eq!(all2.len(), 2);
        assert_eq!(sel2.as_deref(), Some("proj-2"));
    }
}
