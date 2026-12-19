use flux_lsp::lsp_types::RenameParams;
use flux_lsp::lsp_types::request::Rename;
use gpui::prelude::*;
use gpui::{
    App, Context, DismissEvent, EventEmitter, FocusHandle, Focusable, Render, SharedString,
    WeakEntity, Window, div, px,
};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::input::{InputEvent, TextInput};
use crate::base::theme::{self, Theme};
use crate::editor::navigation::{Request, error_message};
use crate::editor::ui::rename::{
    Confirm, Dismiss, RenameField, State, WIDTH, apply_workspace_edit,
};
use crate::i18n::tr;
use crate::workspace::Workspace;

impl EventEmitter<DismissEvent> for RenameField {}

impl RenameField {
    pub(in crate::editor::ui::rename) fn new(
        request: Request,
        name: String,
        workspace: WeakEntity<Workspace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| {
            let mut input = TextInput::new(tr("New name"), cx).code();
            input.set_text(&name, cx);
            input.select_all(cx);
            input
        });
        // Typing clears the error of the previous attempt.
        let subscription = cx.subscribe_in(&input, window, |this, _, event, _, cx| match event {
            InputEvent::Changed => {
                if matches!(this.state, State::Failed(_)) {
                    this.state = State::Editing;
                    cx.notify();
                }
            }
        });
        Self {
            position: request.position_params(),
            server: request.server,
            old_name: name,
            input,
            workspace,
            state: State::Editing,
            _subscription: subscription,
        }
    }

    fn confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.state, State::Renaming { .. }) {
            return;
        }
        let new_name = self.input.read(cx).text().trim().to_string();
        if new_name.is_empty() {
            self.state = State::Failed(tr("Type a new name").into());
            return cx.notify();
        }
        if new_name == self.old_name {
            return cx.emit(DismissEvent);
        }
        let response = self.server.request::<Rename>(RenameParams {
            text_document_position: self.position.clone(),
            new_name,
            work_done_progress_params: Default::default(),
        });
        let server = self.server.clone();
        let workspace = self.workspace.clone();
        let task = cx.spawn_in(window, async move |this, cx| {
            let failure: SharedString = match response.await {
                Ok(Some(edit)) => {
                    let applied = workspace.update_in(cx, |workspace, window, cx| {
                        apply_workspace_edit(workspace, &edit, server.clone(), window, cx)
                    });
                    match applied {
                        Ok(Ok(())) => {
                            this.update(cx, |_, cx| cx.emit(DismissEvent)).ok();
                            return;
                        }
                        Ok(Err(error)) => error.into(),
                        Err(_) => return,
                    }
                }
                Ok(None) => tr("Nothing to rename here").into(),
                Err(error) => match error_message("{0}", &error, &server) {
                    Some(message) => message.into(),
                    None => return,
                },
            };
            this.update(cx, |this, cx| {
                this.state = State::Failed(failure);
                cx.notify();
            })
            .ok();
        });
        self.state = State::Renaming { _task: task };
        cx.notify();
    }
}

impl Focusable for RenameField {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl Render for RenameField {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let footer = match &self.state {
            State::Editing => {
                ui::hint_bar(&[("↵", tr("rename")), ("esc", tr("cancel"))], ui).into_any_element()
            }
            State::Renaming { .. } => div().child(tr("Renaming…")).into_any_element(),
            State::Failed(error) => div()
                .flex()
                .items_center()
                .gap_1p5()
                .text_color(ui.error)
                .child(icon(IconName::Warning, ui.error).size(px(13.)))
                .child(div().min_w_0().child(error.clone()))
                .into_any_element(),
        };
        ui::popover(ui)
            .key_context("RenameField")
            .w(px(WIDTH))
            .p_2()
            .flex()
            .flex_col()
            .gap_2()
            .on_action(cx.listener(Self::confirm))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .child(self.input.clone())
            .child(
                div()
                    .px_1()
                    .pb_0p5()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(footer),
            )
    }
}
