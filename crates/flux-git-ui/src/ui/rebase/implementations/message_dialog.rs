use gpui::prelude::*;
use gpui::{
    App, ClickEvent, Context, DismissEvent, EventEmitter, FocusHandle, Focusable, Render,
    SharedString, Window, div, px,
};

use crate::ui::rebase::{ConfirmMessage, DismissMessage, MessageDialog};
use flux_base::components::{self as ui, RADIUS_MD};
use flux_base::i18n::tr;
use flux_base::icons::IconName;
use flux_base::sheet::{self, Sheet, SheetButton};
use flux_base::theme::Theme;
use flux_editor::Editor;

const FIELD_HEIGHT: f32 = 180.;

// --- The message dialog: Edit Commit Message…, Squash Into… ---

pub type OnMessage = Box<dyn FnOnce(String, &mut Window, &mut App)>;

impl EventEmitter<DismissEvent> for MessageDialog {}

impl MessageDialog {
    pub fn new(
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

    pub fn on_confirm(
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
        let field = ui::focus_field(
            div()
                .h(px(FIELD_HEIGHT))
                .pl_1()
                .pt_1()
                .rounded(px(RADIUS_MD))
                .bg(ui.input_background)
                .border_1()
                .child(self.message.clone()),
            "message-dialog-ring",
            focused,
            ui,
        );
        Sheet::new(IconName::Commit, self.title.clone())
            .keys("CommitMessageDialog", &self.message.focus_handle(cx))
            .width(sheet::WIDE)
            .child(sheet::text(self.subtitle.clone(), ui))
            .child(div().w_full().child(field))
            .aside(ui::hint_bar(&[("⌘↵", tr("confirm"))], ui))
            .cancel(
                tr("Cancel"),
                cx.listener(|_, _, _, cx| cx.emit(DismissEvent)),
            )
            .button(
                SheetButton::main(
                    self.confirm_label.clone(),
                    cx.listener(|this, _: &ClickEvent, window, cx| this.confirm(window, cx)),
                )
                .enabled(valid),
            )
            .draw(window, cx)
            .on_action(cx.listener(|this, _: &ConfirmMessage, window, cx| this.confirm(window, cx)))
            .on_action(cx.listener(|_, _: &DismissMessage, _, cx| cx.emit(DismissEvent)))
            // Esc in the field (with nothing selected in it) cancels.
            .on_action(cx.listener(|_, _: &flux_editor::Cancel, _, cx| cx.emit(DismissEvent)))
    }
}
