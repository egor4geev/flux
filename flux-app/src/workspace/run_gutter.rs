//! The marks ▶ of the code in the window: their menu and ⌃⇧R run what they stand at in the run panel.

use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{Context, Div, Entity, Window};

use super::Workspace;
use crate::base::context_menu::ContextMenu;
use crate::base::icons::IconName;
use crate::base::theme::Theme;
use crate::debug::actions::{DebugAtCaret, DebugMark};
use crate::i18n::{tr, trf};
use crate::run::actions::{ConfigureMark, RunAtCaret, RunFileTests, RunMark};
use crate::run::api::{MarkClicked, RunRequest};
use crate::run::{RunMarks, RunPanel};

pub(super) fn run_gutter_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(cx.listener(|this, _: &RunAtCaret, window, cx| this.run_at_caret(window, cx)))
        .on_action(cx.listener(|this, _: &RunMark, window, cx| this.run_clicked(false, window, cx)))
        .on_action(
            cx.listener(|this, _: &RunFileTests, window, cx| this.run_clicked(true, window, cx)),
        )
        .on_action(cx.listener(|this, _: &ConfigureMark, window, cx| {
            if let Some(clicked) = this.run.clicked.take() {
                let config = clicked.target.configuration_to_save();
                this.open_run_config_modal(Some(config), window, cx);
            }
        }))
}

impl Workspace {
    pub(super) fn build_run_marks(
        root: Option<PathBuf>,
        panel: &Entity<RunPanel>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<RunMarks> {
        let marks = cx.new(|cx| RunMarks::new(root, panel, cx));
        cx.subscribe_in(
            &marks,
            window,
            |this, _, clicked: &MarkClicked, window, cx| this.open_mark_menu(clicked, window, cx),
        )
        .detach();
        marks
    }

    /// The menu of a mark: to run what it stands at or all the tests of the file, to keep it as a
    /// configuration of the project. ⌃⇧R is there when it would run the same.
    fn open_mark_menu(
        &mut self,
        clicked: &MarkClicked,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let green = Theme::ui(cx).success;
        let debugger = self.debug.debugger.read(cx);
        let can_debug = debugger.adapter_for(&clicked.target.config).is_some();
        let menu = cx.new(|cx| {
            let menu = ContextMenu::new(window, cx).enter_runs_first();
            let run = trf("Run “{0}”", &[&clicked.target.name]);
            let menu = match clicked.at_caret {
                true => menu.entry_with_icon(run, IconName::Play, green, RunAtCaret),
                false => menu.entry_with_icon(run, IconName::Play, green, RunMark),
            };
            let menu = match (can_debug, clicked.at_caret) {
                (false, _) => menu,
                (true, true) => menu
                    .entry(trf("Debug “{0}”", &[&clicked.target.name]), DebugAtCaret)
                    .icon(IconName::Bug),
                (true, false) => menu
                    .entry(trf("Debug “{0}”", &[&clicked.target.name]), DebugMark)
                    .icon(IconName::Bug),
            };
            let menu = match clicked.all_tests {
                Some(_) => menu
                    .entry(tr("Run all tests in file"), RunFileTests)
                    .icon(IconName::Flask),
                None => menu,
            };
            menu.separator()
                .entry(tr("Edit configuration…"), ConfigureMark)
                .icon(IconName::Settings)
        });
        self.run.clicked = Some(clicked.clone());
        self.show_menu(menu, clicked.position, window, cx);
    }

    /// An item of the mark's menu: the target itself, or all the tests of its file.
    fn run_clicked(&mut self, whole_file: bool, window: &mut Window, cx: &mut Context<Self>) {
        let target = self
            .run
            .clicked
            .take()
            .and_then(|clicked| match whole_file {
                true => clicked.all_tests,
                false => Some(clicked.target),
            });
        if let Some(target) = target {
            self.run_request(RunRequest::mark(target), window, cx);
        }
    }

    /// ⌃⇧R: runs what the caret stands in.
    fn run_at_caret(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.active_editor() else {
            return;
        };
        let target = self.run.marks.read(cx).at_caret(&editor, cx);
        cx.spawn_in(window, async move |this, cx| {
            let target = target.await;
            this.update_in(cx, |this, window, cx| match target {
                Some(target) => this.run_request(RunRequest::mark(target), window, cx),
                None => editor.update(cx, |editor, cx| {
                    editor.show_status(tr("Nothing to run at the caret").into(), cx)
                }),
            })
            .ok();
        })
        .detach();
    }
}
