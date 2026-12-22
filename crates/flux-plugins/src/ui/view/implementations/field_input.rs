use gpui::{App, FocusHandle, Focusable};

use crate::ui::view::FieldInput;

impl FieldInput {
    pub(in crate::ui::view) fn text(&self, cx: &App) -> String {
        match self {
            FieldInput::Line(input) => input.read(cx).text(),
            FieldInput::Lines(input) => input.read(cx).text(),
        }
    }

    pub(in crate::ui::view) fn set_text(&self, text: &str, cx: &mut App) {
        match self {
            FieldInput::Line(input) => input.update(cx, |input, cx| input.set_text(text, cx)),
            FieldInput::Lines(input) => input.update(cx, |input, cx| input.set_text(text, cx)),
        }
    }

    pub(in crate::ui::view) fn multiline(&self) -> bool {
        matches!(self, FieldInput::Lines(_))
    }

    pub(in crate::ui::view) fn focus_handle(&self, cx: &App) -> FocusHandle {
        match self {
            FieldInput::Line(input) => input.focus_handle(cx),
            FieldInput::Lines(input) => input.focus_handle(cx),
        }
    }
}
