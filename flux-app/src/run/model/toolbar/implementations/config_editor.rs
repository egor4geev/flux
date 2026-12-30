#[cfg(test)]
use std::fs;
use std::path::Path;

use crate::run::model::toolbar::{
    ConfigWrite, ConfigsWritten, EditorSnapshot, MovedConfig, project_id,
};

/// Reads `.flux/run.toml` safely once and parses `saved_project` from that exact snapshot.
pub(crate) fn load_editor_snapshot(root: &Path) -> EditorSnapshot {
    let auto_configs = flux_run::detect_project(root);
    let baseline_raw = match flux_run::read_project_raw(root).map_err(|err| err.to_string()) {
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

/// Returns `Ok(())` only if `.flux/run.toml` on disk still matches `baseline_raw`.
fn verify_unchanged(root: &Path, baseline_raw: Option<&str>) -> Result<(), String> {
    let current = flux_run::read_project_raw(root).map_err(|err| err.to_string())?;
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

/// Writes the whole file at once, unless somebody has changed it since the window read it.
pub(crate) fn write_configs(root: &Path, write: ConfigWrite) -> Result<ConfigsWritten, String> {
    verify_unchanged(root, write.baseline_raw.as_deref())?;
    let (was, now): (Vec<_>, Vec<_>) = write.entries.into_iter().unzip();
    flux_run::save_project_file(root, &now).map_err(|err| err.to_string())?;
    let configs = flux_run::load_all(root);
    let by_id = |id: &str| configs.iter().find(|config| config.id == id);
    let moved = was.into_iter().enumerate().filter_map(|(place, was)| {
        let now = by_id(&project_id(place))?.clone();
        Some(MovedConfig { was, now })
    });
    let selected = match write.select {
        Some(id) => by_id(&id),
        None => configs.first(),
    };
    Ok(ConfigsWritten {
        moved: moved.collect(),
        selected_id: selected.map(|config| config.id.clone()),
        raw: flux_run::read_project_raw(root).map_err(|err| err.to_string())?,
        configs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_run::{RUN_CONFIG_REL_PATH, RunConfig};

    use crate::run::model::toolbar::ConfigBook;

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

        let mut book = ConfigBook::new(snap, None, || RunConfig::new_project("", "New"));
        let mut form = book.form().unwrap();
        form.name = "Edited".into();
        book.keep(form);
        let write = book.write().unwrap().unwrap();
        let err = write_configs(dir.path(), write).unwrap_err();
        assert_eq!(err, "conflict");
        assert_eq!(
            fs::read_to_string(dir.path().join(RUN_CONFIG_REL_PATH)).unwrap(),
            external
        );

        let del_err = write_configs(dir.path(), book.write_without(0)).unwrap_err();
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
    fn of_two_with_one_name_the_saved_one_is_chosen() {
        let dir = tempfile::tempdir().unwrap();
        let blank = || RunConfig::new_project("", "Same Name");
        for (place, command) in ["cargo run", "cargo test"].into_iter().enumerate() {
            let mut book = ConfigBook::new(load_editor_snapshot(dir.path()), None, blank);
            book.start_draft(blank());
            let mut form = book.form().unwrap();
            form.command = command.into();
            book.keep(form);
            let write = book.write().unwrap().unwrap();
            let written = write_configs(dir.path(), write).unwrap();
            assert_eq!(written.configs.len(), place + 1);
            assert_eq!(written.selected_id, Some(project_id(place)));
        }
    }
}
