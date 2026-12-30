use std::path::PathBuf;
use std::rc::Rc;

use flux_run::{RunConfig, RunKind};
use gpui::prelude::*;
use gpui::{
    App, Context, DismissEvent, EventEmitter, FocusHandle, Focusable, ScrollHandle, SharedString,
    Task, Window,
};

use crate::base::components::Segments;
use crate::base::dialog::Dialog;
use crate::base::icons::IconName;
use crate::i18n::{tr, trf};
use crate::run::model::toolbar::{
    ConfigBook, ConfigFault, ConfigWrite, ConfigsWritten, EditingTarget, EditorSnapshot, EnvField,
    load_editor_snapshot, write_configs,
};
use crate::run::ui::toolbar::enums::run_config_modal_event::RunConfigModalEvent;
use crate::run::ui::toolbar::structs::config_fields::ConfigFields;
use crate::run::ui::toolbar::structs::run_config_modal::RunConfigModal;

impl EventEmitter<DismissEvent> for RunConfigModal {}
impl EventEmitter<RunConfigModalEvent> for RunConfigModal {}

impl Focusable for RunConfigModal {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

// --- The configurations and the form ---

impl RunConfigModal {
    /// `edited` — the configuration to start with ([`ConfigBook::new`]).
    pub(crate) fn new(
        project_root: PathBuf,
        edited: Option<RunConfig>,
        cx: &mut Context<Self>,
    ) -> Self {
        let root = project_root.clone();
        let reading = cx.background_spawn(async move { load_editor_snapshot(&root) });
        cx.spawn(async move |this, cx| {
            let snapshot = reading.await;
            this.update(cx, |this, cx| this.show(snapshot, edited, cx))
                .ok();
        })
        .detach();
        Self {
            project_root,
            book: None,
            fields: None,
            blocked: false,
            writing: false,
            asking: false,
            fault: None,
            error_message: None,
            kind_segments: Rc::new(Segments::default()),
            sidebar_scroll: ScrollHandle::new(),
            form_scroll: ScrollHandle::new(),
            focus_handle: cx.focus_handle(),
        }
    }

    /// The files are read.
    fn show(
        &mut self,
        snapshot: EditorSnapshot,
        edited: Option<RunConfig>,
        cx: &mut Context<Self>,
    ) {
        self.blocked = snapshot.load_error.is_some();
        self.error_message = snapshot
            .load_error
            .as_ref()
            .map(|err| trf("Cannot read .flux/run.toml: {0}", &[err]).into());
        self.book = Some(ConfigBook::new(snapshot, edited, blank));
        self.fill(cx);
    }

    /// The form of the configuration chosen in the list.
    fn fill(&mut self, cx: &mut Context<Self>) {
        self.fault = None;
        let form = self.book.as_ref().and_then(ConfigBook::form);
        self.fields = form.map(|form| ConfigFields::new(&form, cx));
        self.lock(cx);
        self.sidebar_scroll.scroll_to_item(self.row_in_list());
        cx.notify();
    }

    fn lock(&self, cx: &mut Context<Self>) {
        if let Some(fields) = &self.fields {
            fields.lock(self.blocked || self.writing, cx);
        }
    }

    /// Which child of the list the chosen one is: the groups begin with their names.
    fn row_in_list(&self) -> usize {
        let Some(book) = &self.book else {
            return 0;
        };
        let new = book.drafts().count();
        let saved = match book.saved().count() {
            0 => 0,
            count => count + 1,
        };
        match book.current() {
            EditingTarget::NewDraft(index) => index,
            EditingTarget::SavedProject(index) => new + 1 + index,
            EditingTarget::AutoCopy(index) => new + saved + 1 + index,
        }
    }

    /// Something was typed or chosen in the form.
    pub(in crate::run::ui::toolbar) fn edited(&mut self, cx: &mut Context<Self>) {
        let (Some(book), Some(fields)) = (&mut self.book, &self.fields) else {
            return;
        };
        if book.keep(fields.form(cx)) {
            self.fault = None;
            if !self.blocked {
                self.error_message = None;
            }
        }
        cx.notify();
    }

    /// The form waits: there is nothing to change yet, or nothing can be changed now.
    pub(in crate::run::ui::toolbar) fn is_locked(&self) -> bool {
        self.book.is_none() || self.blocked || self.writing
    }

    /// The fields give way to those of another configuration, and the keyboard stays in the window.
    fn change_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.fill(cx);
        self.form_scroll.set_offset(gpui::Point::default());
        window.focus(&self.focus_handle);
    }

    pub(in crate::run::ui::toolbar) fn select_target(
        &mut self,
        target: EditingTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.writing {
            return;
        }
        if let Some(book) = &mut self.book
            && book.current() != target
        {
            book.select(target);
            self.change_form(window, cx);
        }
    }

    pub(in crate::run::ui::toolbar) fn start_new_draft(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_locked() {
            return;
        }
        if let Some(book) = &mut self.book {
            book.start_draft(blank());
        }
        self.change_form(window, cx);
        if let Some(fields) = &self.fields {
            // What is typed takes the place of “New Run Target”.
            fields.name.update(cx, |name, cx| name.select_all(cx));
            window.focus(&fields.name.focus_handle(cx));
        }
    }

    pub(in crate::run::ui::toolbar) fn set_kind(&mut self, kind: RunKind, cx: &mut Context<Self>) {
        if self.is_locked() {
            return;
        }
        if let Some(fields) = &mut self.fields {
            fields.kind = kind;
        }
        self.edited(cx);
    }

    pub(in crate::run::ui::toolbar) fn add_env_row(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_locked() {
            return;
        }
        if let Some(fields) = &mut self.fields {
            fields.add_variable(&EnvField::default(), cx);
            if let Some(row) = fields.env.last() {
                window.focus(&row.key.focus_handle(cx));
            }
        }
        cx.notify();
    }

    pub(in crate::run::ui::toolbar) fn remove_env_row(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_locked() {
            return;
        }
        if let Some(fields) = &mut self.fields
            && index < fields.env.len()
        {
            fields.env.remove(index);
            window.focus(&self.focus_handle);
        }
        self.edited(cx);
    }
}

// --- Saving, deleting, closing ---

impl RunConfigModal {
    /// All the changes go to the file at once; `true` — they are there, or there were none. The one
    /// that can't be saved comes into the form with what is wrong under its field.
    fn save_all(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Task<bool> {
        if self.is_locked() {
            return Task::ready(false);
        }
        let write = self.book.as_ref().map(ConfigBook::write);
        match write {
            None | Some(Ok(None)) => Task::ready(true),
            Some(Ok(Some(write))) => self.write(write, ConfigBook::written, cx),
            Some(Err((target, fault))) => {
                self.select_target(target, window, cx);
                self.fault = Some(fault);
                self.focus_fault(fault, window, cx);
                cx.notify();
                Task::ready(false)
            }
        }
    }

    fn focus_fault(&self, fault: ConfigFault, window: &mut Window, cx: &App) {
        let Some(fields) = &self.fields else {
            return;
        };
        let variable = |row: usize| match fields.env.get(row) {
            Some(row) => &row.key,
            None => &fields.command,
        };
        let input = match fault {
            ConfigFault::NoName => &fields.name,
            ConfigFault::NoCommand | ConfigFault::BadCommand => &fields.command,
            ConfigFault::BadPreLaunch => &fields.pre_launch,
            ConfigFault::BadVariable(row) | ConfigFault::SameVariable(row) => variable(row),
        };
        window.focus(&input.focus_handle(cx));
    }

    /// Writes the file away from the UI thread; `then` tells the configurations of the window.
    fn write(
        &mut self,
        write: ConfigWrite,
        then: impl FnOnce(&mut ConfigBook, &ConfigsWritten) + 'static,
        cx: &mut Context<Self>,
    ) -> Task<bool> {
        self.writing = true;
        self.error_message = None;
        self.lock(cx);
        cx.notify();
        let root = self.project_root.clone();
        let writing = cx.background_spawn(async move { write_configs(&root, write) });
        cx.spawn(async move |this, cx| {
            let result = writing.await;
            let written = this.update(cx, |this, cx| {
                this.writing = false;
                match result {
                    Ok(written) => {
                        if let Some(book) = &mut this.book {
                            then(book, &written);
                        }
                        this.fill(cx);
                        cx.emit(RunConfigModalEvent::Saved(Box::new(written)));
                        true
                    }
                    Err(err) => {
                        this.error_message = Some(format_persist_error(&err));
                        this.lock(cx);
                        cx.notify();
                        false
                    }
                }
            });
            written.unwrap_or(false)
        })
    }

    pub(in crate::run::ui::toolbar) fn save(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.asking {
            return;
        }
        let saved = self.save_all(window, cx);
        self.close_after(saved, cx);
    }

    /// The window closes once `done` says so.
    fn close_after(&self, done: Task<bool>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            if done.await {
                this.update(cx, |_, cx| cx.emit(DismissEvent)).ok();
            }
        })
        .detach();
    }

    pub(in crate::run::ui::toolbar) fn can_delete(&self) -> bool {
        !self.is_locked() && self.book.as_ref().is_some_and(ConfigBook::can_delete)
    }

    /// The one in the form goes. The window stays while the others have changes to save.
    pub(in crate::run::ui::toolbar) fn delete_current(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_delete() {
            return;
        }
        let Some(book) = &mut self.book else {
            return;
        };
        window.focus(&self.focus_handle);
        match book.current() {
            EditingTarget::NewDraft(index) => {
                book.drop_draft(index, blank);
                self.change_form(window, cx);
            }
            EditingTarget::SavedProject(index) => {
                let write = book.write_without(index);
                let deleted = self.write(write, move |book, it| book.deleted(index, it, blank), cx);
                cx.spawn(async move |this, cx| {
                    let deleted = deleted.await;
                    this.update(cx, |this, cx| {
                        if deleted && !this.has_unsaved() && !this.has_drafts() {
                            cx.emit(DismissEvent);
                        }
                    })
                    .ok();
                })
                .detach();
            }
            EditingTarget::AutoCopy(_) => {}
        }
    }

    /// What came from a mark in the code still waits for Save.
    fn has_drafts(&self) -> bool {
        let book = self.book.as_ref();
        book.is_some_and(|book| !book.unsaved_names().is_empty())
    }

    /// Closing the window would lose something.
    pub(crate) fn has_unsaved(&self) -> bool {
        self.writing || self.book.as_ref().is_some_and(ConfigBook::has_changes)
    }

    /// Esc, × and “Cancel”: with changes, asks first.
    pub(crate) fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.has_unsaved() {
            return cx.emit(DismissEvent);
        }
        let confirmed = self.confirm_close(window, cx);
        self.close_after(confirmed, cx);
    }

    /// Before the window closes: one question about all the changes; `true` — they are saved, or
    /// may go.
    pub(crate) fn confirm_close(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Task<bool> {
        if self.asking || self.writing {
            return Task::ready(false);
        }
        let names = match &self.book {
            Some(book) if book.has_changes() => book.unsaved_names().join(", "),
            _ => return Task::ready(true),
        };
        self.asking = true;
        let answer = Dialog::info(tr("Save the changes?"))
            .icon(IconName::Play)
            .message(trf("Not saved: {0}.", &[&names]))
            .primary(tr("Save"))
            .danger(tr("Don’t Save"))
            .cancel(tr("Cancel"))
            .show(window, cx);
        cx.spawn_in(window, async move |this, cx| {
            let answer = answer.await;
            let saved = this.update_in(cx, |this, window, cx| {
                this.asking = false;
                match answer {
                    Some(0) => this.save_all(window, cx),
                    Some(1) => Task::ready(true),
                    _ => Task::ready(false),
                }
            });
            match saved {
                Ok(saved) => saved.await,
                Err(_) => false,
            }
        })
    }
}

fn blank() -> RunConfig {
    RunConfig::new_project("", tr("New Run Target"))
}

/// What to say under the field that keeps a configuration from being saved.
pub(in crate::run::ui::toolbar) fn explain_fault(fault: ConfigFault) -> &'static str {
    match fault {
        ConfigFault::NoName => tr("Enter a configuration name"),
        ConfigFault::NoCommand => tr("Enter a command to run"),
        ConfigFault::BadCommand | ConfigFault::BadPreLaunch => {
            tr("The command can’t be read: check its quotes")
        }
        ConfigFault::BadVariable(_) => tr("A variable needs a name without “=”"),
        ConfigFault::SameVariable(_) => tr("Two variables have the same name"),
    }
}

fn format_persist_error(err: &str) -> SharedString {
    if err == "conflict" {
        tr(".flux/run.toml was modified outside Flux. Close and reopen to reload.").into()
    } else {
        trf("Could not save .flux/run.toml: {0}", &[&err]).into()
    }
}
