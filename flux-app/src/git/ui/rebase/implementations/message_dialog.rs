use gpui::prelude::*;
use gpui::{
    App, ClickEvent, Context, DismissEvent, EventEmitter, FocusHandle, Focusable, FontWeight,
    Render, SharedString, Window, div, px,
};

use crate::base::components::{self as ui, RADIUS_MD};
use crate::base::theme::{self, Theme};
use crate::editor::Editor;
use crate::git::ui::rebase::{ConfirmMessage, DismissMessage, MessageDialog};
use crate::i18n::tr;

const MESSAGE_DIALOG_WIDTH: f32 = 560.;

const MESSAGE_DIALOG_HEIGHT: f32 = 180.;

// --- The message dialog: Edit Commit Message…, Squash Into… ---

pub(in crate::git::ui::rebase) type OnMessage = Box<dyn FnOnce(String, &mut Window, &mut App)>;

impl EventEmitter<DismissEvent> for MessageDialog {}

impl MessageDialog {
    pub(in crate::git::ui::rebase) fn new(
        title: impl Into<SharedString>,
        subtitle: impl Into<SharedString>,
        text: &str,
        confirm_label: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let text = text.to_string();
        let message = cx.new(|cx| {
            let mut editor = Editor::message(tr("Commit Message"), window, cx);
            editor.replace_ranges(vec![(0..0, text)], cx);
            editor
                .document_mut()
                .set_selection(flux_core::Selection::point(0));
            editor
        });
        let subscription = cx.observe(&message, |_, _, cx| cx.notify());
        window.focus(&message.focus_handle(cx));
        Self {
            title: title.into(),
            subtitle: subtitle.into(),
            confirm_label: confirm_label.into(),
            message,
            on_confirm: None,
            _subscription: subscription,
        }
    }

    pub(in crate::git::ui::rebase) fn on_confirm(
        mut self,
        on_confirm: impl FnOnce(String, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_confirm = Some(Box::new(on_confirm));
        self
    }

    fn text(&self, cx: &App) -> String {
        self.message.read(cx).document().text().to_string()
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text(cx);
        if text.trim().is_empty() {
            return;
        }
        cx.emit(DismissEvent);
        if let Some(on_confirm) = self.on_confirm.take() {
            on_confirm(text, window, cx);
        }
    }
}

impl Focusable for MessageDialog {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.message.focus_handle(cx)
    }
}

impl Render for MessageDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let valid = !self.text(cx).trim().is_empty();
        let focused = self.message.focus_handle(cx).is_focused(window);
        ui::popover(ui)
            .key_context("CommitMessageDialog")
            .on_action(cx.listener(|this, _: &ConfirmMessage, window, cx| this.confirm(window, cx)))
            .on_action(cx.listener(|_, _: &DismissMessage, _, cx| cx.emit(DismissEvent)))
            // Esc in the field (with nothing selected in it) cancels.
            .on_action(cx.listener(|_, _: &crate::editor::Cancel, _, cx| cx.emit(DismissEvent)))
            .w(px(MESSAGE_DIALOG_WIDTH))
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.title.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.dim)
                            .truncate()
                            .child(self.subtitle.clone()),
                    ),
            )
            .child(ui::focus_field(
                div()
                    .h(px(MESSAGE_DIALOG_HEIGHT))
                    .pl_1()
                    .pt_1()
                    .rounded(px(RADIUS_MD))
                    .bg(ui.input_background)
                    .border_1()
                    .child(self.message.clone()),
                "message-dialog-ring",
                focused,
                ui,
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .child(ui::hint_bar(&[("⌘↵", tr("confirm"))], ui)),
                    )
                    .child(
                        ui::text_button("message-dialog-cancel", tr("Cancel"), false, ui)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
                    )
                    .child(
                        ui::primary_button(
                            "message-dialog-ok",
                            self.confirm_label.clone(),
                            valid,
                            ui,
                        )
                        .when(valid, |button| {
                            button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                                this.confirm(window, cx)
                            }))
                        }),
                    ),
            )
    }
}
