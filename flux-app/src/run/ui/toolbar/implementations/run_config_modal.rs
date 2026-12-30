use std::path::PathBuf;
use std::rc::Rc;

use flux_run::{ConfigSource, RunConfig, RunKind};
use gpui::prelude::*;
use gpui::{
    App, Context, DismissEvent, EventEmitter, FocusHandle, Focusable, ScrollHandle, Window,
};

use crate::base::components::Segments;
use crate::base::input::{InputEvent, TextInput};
use crate::i18n::{tr, trf};
use crate::run::model::toolbar::{
    EditingTarget, delete_project_entry, format_command_for_input, load_editor_snapshot,
    resolve_edited_command, resolve_edited_env_value, save_project_entry,
};
use crate::run::ui::toolbar::enums::run_config_modal_event::RunConfigModalEvent;
use crate::run::ui::toolbar::structs::env_row_inputs::EnvRowInputs;
use crate::run::ui::toolbar::structs::run_config_modal::RunConfigModal;

impl EventEmitter<DismissEvent> for RunConfigModal {}
impl EventEmitter<RunConfigModalEvent> for RunConfigModal {}

impl Focusable for RunConfigModal {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl RunConfigModal {
    /// `edited` — the configuration to start with ([`pick_initial_target`]).
    pub(crate) fn new(
        project_root: PathBuf,
        edited: Option<RunConfig>,
        cx: &mut Context<Self>,
    ) -> Self {
        let snapshot = load_editor_snapshot(&project_root);
        let blocked = snapshot.load_error.is_some();
        let error_message = snapshot
            .load_error
            .as_ref()
            .map(|err| trf("Cannot read .flux/run.toml: {0}", &[err]).into());
        let (editing, initial_cfg) =
            pick_initial_target(&snapshot.saved_project, &snapshot.auto_configs, edited);
        let name_input = cx.new(|cx| TextInput::new(tr("Configuration name"), cx).in_dialog());
        let command_input = cx.new(|cx| TextInput::new("cargo run", cx).code().in_dialog());
        let cwd_input = cx.new(|cx| TextInput::new("${projectRoot}", cx).code().in_dialog());
        let pre_launch_input = cx.new(|cx| {
            TextInput::new(tr("Optional build command"), cx)
                .code()
                .in_dialog()
        });
        let subs = [
            cx.subscribe(&name_input, |this, _, _: &InputEvent, cx| {
                if !this.blocked {
                    this.error_message = None;
                }
                cx.notify();
            }),
            cx.subscribe(&command_input, |this, _, _: &InputEvent, cx| {
                if !this.blocked {
                    this.error_message = None;
                }
                cx.notify();
            }),
            cx.subscribe(&cwd_input, |_, _, _: &InputEvent, cx| cx.notify()),
            cx.subscribe(&pre_launch_input, |_, _, _: &InputEvent, cx| cx.notify()),
        ];
        let mut modal = Self {
            project_root,
            baseline_raw: snapshot.baseline_raw,
            saved_project: snapshot.saved_project,
            auto_configs: snapshot.auto_configs,
            editing,
            blocked,
            editing_kind: initial_cfg.kind,
            editing_language: initial_cfg.language,
            orig_cmd_input: String::new(),
            orig_command: String::new(),
            orig_args: Vec::new(),
            name_input,
            command_input,
            cwd_input,
            pre_launch_input,
            env_rows: Vec::new(),
            kind_segments: Rc::new(Segments::default()),
            error_message,
            sidebar_scroll: ScrollHandle::new(),
            form_scroll: ScrollHandle::new(),
            focus_handle: cx.focus_handle(),
            _subscriptions: subs.into_iter().collect(),
        };
        modal.load_into_inputs(editing, &initial_cfg, cx);
        modal
    }

    pub(in crate::run::ui::toolbar) fn load_into_inputs(
        &mut self,
        target: EditingTarget,
        cfg: &RunConfig,
        cx: &mut Context<Self>,
    ) {
        self.editing = target;
        self.editing_kind = cfg.kind;
        self.editing_language = cfg.language;
        if !self.blocked {
            self.error_message = None;
        }
        let name = cfg.name.clone();
        let cmd_input = format_command_for_input(&cfg.command, &cfg.args);
        self.orig_command = cfg.command.clone();
        self.orig_args = cfg.args.clone();
        let cwd = cfg.cwd.clone().unwrap_or_else(|| "${projectRoot}".into());
        let pre = cfg.pre_launch.clone().unwrap_or_default();
        self.name_input
            .update(cx, |input, cx| input.set_text(&name, cx));
        self.command_input
            .update(cx, |input, cx| input.set_text(&cmd_input, cx));
        // Capture the normalized single-line text after `set_text` so untouched commands with
        // `\t` or `\n` still compare equal and keep `(orig_command, orig_args)` intact.
        self.orig_cmd_input = self.command_input.read(cx).text();
        self.cwd_input
            .update(cx, |input, cx| input.set_text(&cwd, cx));
        self.pre_launch_input
            .update(cx, |input, cx| input.set_text(&pre, cx));
        self.env_rows = cfg
            .env
            .iter()
            .map(|(k, v)| self.make_env_row(k, v, cx))
            .collect();
        cx.notify();
    }

    fn make_env_row(&mut self, k: &str, v: &str, cx: &mut Context<Self>) -> EnvRowInputs {
        let key_text = k.to_string();
        let val_text = v.to_string();
        let key = cx.new(|cx| {
            let mut input = TextInput::new(tr("Key"), cx).code().in_dialog();
            input.set_text(&key_text, cx);
            input
        });
        let value = cx.new(|cx| {
            let mut input = TextInput::new(tr("Value"), cx).code().in_dialog();
            input.set_text(&val_text, cx);
            input
        });
        let orig_value_shown = value.read(cx).text();
        self._subscriptions
            .push(cx.subscribe(&key, |_, _, _: &InputEvent, cx| cx.notify()));
        self._subscriptions
            .push(cx.subscribe(&value, |_, _, _: &InputEvent, cx| cx.notify()));
        EnvRowInputs {
            key,
            value,
            orig_value_raw: val_text,
            orig_value_shown,
        }
    }

    pub(in crate::run::ui::toolbar) fn draft_config(&self, cx: &App) -> RunConfig {
        let raw_cmd = self.command_input.read(cx).text();
        let (command, args) = resolve_edited_command(
            &raw_cmd,
            &self.orig_cmd_input,
            &self.orig_command,
            &self.orig_args,
        )
        .unwrap_or_else(|_| (raw_cmd.trim().to_string(), Vec::new()));
        let cwd = self.cwd_input.read(cx).text();
        let pre = self.pre_launch_input.read(cx).text();
        let env = self
            .env_rows
            .iter()
            .filter_map(|row| {
                let k = row.key.read(cx).text().trim().to_string();
                let shown = row.value.read(cx).text();
                let v =
                    resolve_edited_env_value(&shown, &row.orig_value_shown, &row.orig_value_raw);
                (!k.is_empty()).then_some((k, v))
            })
            .collect();
        RunConfig {
            id: String::new(),
            name: self.name_input.read(cx).text().trim().to_string(),
            kind: self.editing_kind,
            language: self.editing_language,
            source: ConfigSource::Project,
            source_label: flux_run::RUN_CONFIG_REL_PATH.into(),
            command,
            args,
            cwd: (!cwd.trim().is_empty()).then(|| cwd.trim().to_string()),
            pre_launch: (!pre.trim().is_empty()).then(|| pre.trim().to_string()),
            env,
        }
    }

    pub(in crate::run::ui::toolbar) fn can_delete(&self) -> bool {
        !self.blocked && matches!(self.editing, EditingTarget::SavedProject(_))
    }

    pub(in crate::run::ui::toolbar) fn select_target(
        &mut self,
        target: EditingTarget,
        cx: &mut Context<Self>,
    ) {
        let cfg = match target {
            EditingTarget::SavedProject(i) => self.saved_project.get(i).cloned(),
            EditingTarget::AutoCopy(i) => self.auto_configs.get(i).cloned(),
            EditingTarget::NewDraft => Some(RunConfig::new_project("", tr("New Run Target"))),
        };
        if let Some(cfg) = cfg {
            self.load_into_inputs(target, &cfg, cx);
        }
    }

    pub(in crate::run::ui::toolbar) fn start_new_draft(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let fresh = RunConfig::new_project("", tr("New Run Target"));
        self.load_into_inputs(EditingTarget::NewDraft, &fresh, cx);
        // Its row is the first of the list, which may be scrolled.
        self.sidebar_scroll.set_offset(gpui::Point::default());
        window.focus(&self.name_input.focus_handle(cx));
    }

    pub(in crate::run::ui::toolbar) fn set_kind(&mut self, kind: RunKind, cx: &mut Context<Self>) {
        self.editing_kind = kind;
        cx.notify();
    }

    pub(in crate::run::ui::toolbar) fn add_env_row(&mut self, cx: &mut Context<Self>) {
        let row = self.make_env_row("", "", cx);
        self.env_rows.push(row);
        cx.notify();
    }

    pub(in crate::run::ui::toolbar) fn remove_env_row(
        &mut self,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        if index < self.env_rows.len() {
            self.env_rows.remove(index);
            cx.notify();
        }
    }

    pub(in crate::run::ui::toolbar) fn save(&mut self, cx: &mut Context<Self>) {
        if self.blocked {
            return;
        }
        let raw_cmd = self.command_input.read(cx).text();
        let (command, args) = match resolve_edited_command(
            &raw_cmd,
            &self.orig_cmd_input,
            &self.orig_command,
            &self.orig_args,
        ) {
            Ok(pair) => pair,
            Err(err) => {
                self.error_message = Some(if raw_cmd.trim().is_empty() {
                    tr("Enter a command to run").into()
                } else {
                    trf("Invalid command syntax: {0}", &[&err]).into()
                });
                return cx.notify();
            }
        };
        let mut draft = self.draft_config(cx);
        draft.command = command;
        draft.args = args;
        if draft.name.is_empty() {
            self.error_message = Some(tr("Enter a configuration name").into());
            return cx.notify();
        }
        match save_project_entry(
            &self.project_root,
            self.baseline_raw.as_deref(),
            &self.saved_project,
            self.editing,
            draft,
        ) {
            Ok((configs, selected_id)) => {
                cx.emit(RunConfigModalEvent::Saved {
                    configs,
                    selected_id,
                });
                cx.emit(DismissEvent);
            }
            Err(err) => {
                self.error_message = Some(format_persist_error(&err));
                cx.notify();
            }
        }
    }

    pub(in crate::run::ui::toolbar) fn delete_current(&mut self, cx: &mut Context<Self>) {
        let EditingTarget::SavedProject(index) = self.editing else {
            return;
        };
        if self.blocked {
            return;
        }
        match delete_project_entry(
            &self.project_root,
            self.baseline_raw.as_deref(),
            &self.saved_project,
            index,
        ) {
            Ok((configs, selected_id)) => {
                cx.emit(RunConfigModalEvent::Saved {
                    configs,
                    selected_id,
                });
                cx.emit(DismissEvent);
            }
            Err(err) => {
                self.error_message = Some(format_persist_error(&err));
                cx.notify();
            }
        }
    }
}

/// What the form starts with: `edited`, or the first there is. What a mark in the code runs is in
/// no list: it starts with the one saved under its name before, else with a new one made of it.
fn pick_initial_target(
    saved: &[RunConfig],
    auto: &[RunConfig],
    edited: Option<RunConfig>,
) -> (EditingTarget, RunConfig) {
    if let Some(edited) = edited {
        let saved_as = |same: fn(&RunConfig, &RunConfig) -> bool| {
            saved.iter().position(|config| same(config, &edited))
        };
        if let Some(index) = saved_as(|config, edited| config.id == edited.id) {
            return (EditingTarget::SavedProject(index), saved[index].clone());
        }
        if let Some(index) = auto.iter().position(|config| config.id == edited.id) {
            return (EditingTarget::AutoCopy(index), auto[index].clone());
        }
        if let Some(index) = saved_as(|config, edited| config.name == edited.name) {
            return (EditingTarget::SavedProject(index), saved[index].clone());
        }
        return (EditingTarget::NewDraft, edited);
    }
    if let Some(cfg) = saved.first() {
        return (EditingTarget::SavedProject(0), cfg.clone());
    }
    if let Some(cfg) = auto.first() {
        return (EditingTarget::AutoCopy(0), cfg.clone());
    }
    (
        EditingTarget::NewDraft,
        RunConfig::new_project("", tr("New Run Target")),
    )
}

fn format_persist_error(err: &str) -> gpui::SharedString {
    if err == "conflict" {
        tr(".flux/run.toml was modified outside Flux. Close and reopen to reload.").into()
    } else {
        trf("Could not save .flux/run.toml: {0}", &[&err]).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(id: &str, name: &str) -> RunConfig {
        RunConfig::new_project(id, name)
    }

    #[test]
    fn a_mark_starts_with_what_was_saved_under_its_name_or_a_new_one() {
        let saved = [config("proj-1", "Server"), config("proj-2", "reads")];
        let auto = [config("auto-1", "cargo run")];
        let start = |edited: Option<RunConfig>| {
            let (target, config) = pick_initial_target(&saved, &auto, edited);
            (target, config.name)
        };
        let expected = |target, name: &str| (target, name.to_string());
        assert_eq!(
            start(Some(config("mark-lib-reads", "reads"))),
            expected(EditingTarget::SavedProject(1), "reads")
        );
        assert_eq!(
            start(Some(config("mark-lib-writes", "writes"))),
            expected(EditingTarget::NewDraft, "writes")
        );
        assert_eq!(
            start(Some(config("auto-1", "cargo run"))),
            expected(EditingTarget::AutoCopy(0), "cargo run")
        );
        assert_eq!(
            start(None),
            expected(EditingTarget::SavedProject(0), "Server")
        );
    }
}
