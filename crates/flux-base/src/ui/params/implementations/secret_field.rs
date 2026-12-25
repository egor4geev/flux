use gpui::prelude::*;
use gpui::{App, Context, Div, Entity, Focusable as _, KeyDownEvent, Window, div, px};
use serde_json::Value;

use crate::components as ui;
use crate::i18n::tr;
use crate::input::TextInput;
use crate::params::Param;
use crate::theme::Theme;
use crate::ui::params::SecretField;
use crate::ui::params::implementations::field::{TEXT_WIDTH, save};
use crate::ui::params::implementations::keys::back_from;

impl SecretField {
    pub(in crate::ui::params) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let stop = cx.focus_handle().tab_index(0).tab_stop(true);
        Self {
            input: cx.new(|cx| TextInput::new(tr("Not set"), cx).masked()),
            _forward: cx.on_focus(&stop, window, |this, window, cx| {
                window.focus(&this.input.focus_handle(cx));
            }),
            stop,
        }
    }

    /// Hands the secret over and forgets it.
    fn commit(&mut self, param: &Param, window: &mut Window, cx: &mut Context<Self>) {
        let secret = self.input.read(cx).text().trim().to_string();
        if secret.is_empty() {
            return;
        }
        // A new field: the secret must not come back with Undo.
        self.input = cx.new(|cx| TextInput::new(tr("Not set"), cx).masked());
        cx.notify();
        save(param.clone(), Value::String(secret), window, cx);
    }
}

/// Kept — only that it is, and Clear; not kept — a field that hides what is typed, and Save.
pub(in crate::ui::params) fn secret(state: &Entity<SecretField>, param: &Param, cx: &App) -> Div {
    let ui = Theme::ui(cx);
    let row = div().flex().items_center().gap_2();
    if param.value == true {
        let clear = param.clone();
        return row.child(ui::badge(tr("Saved"), ui.success)).child(
            ui::text_button("clear", tr("Clear"), false, ui).on_click(move |_, window, cx| {
                save(clear.clone(), Value::Null, window, cx);
            }),
        );
    }
    let field = state.read(cx);
    let empty = field.input.read(cx).is_empty();
    let commit = {
        let (state, param) = (state.clone(), param.clone());
        move |window: &mut Window, cx: &mut App| {
            state.update(cx, |field, cx| field.commit(&param, window, cx));
        }
    };
    let entered = commit.clone();
    row.child(
        back_from(div().relative(), field.stop.clone())
            .w(px(TEXT_WIDTH))
            .child(div().absolute().size_0().track_focus(&field.stop))
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "enter" && !event.keystroke.modifiers.modified() {
                    entered(window, cx);
                    cx.stop_propagation();
                }
            })
            .child(field.input.clone()),
    )
    .child(ui::available(
        ui::text_button("save", tr("Save"), false, ui).when(!empty, |button| {
            button.on_click(move |_, window, cx| commit(window, cx))
        }),
        !empty,
    ))
}
