use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, Div, Entity, FocusHandle, Focusable as _, KeyDownEvent, SharedString,
    Window, div, px,
};
use serde_json::Value;

use crate::components as ui;
use crate::input::{InputEvent, TextInput};
use crate::params::{Control, Param, same};
use crate::prompt_input::{PromptInput, PromptInputEvent};
use crate::theme::{self, Theme};
use crate::ui::params::implementations::keys::back_from;
use crate::ui::params::{Field, FieldInput};

/// A pause in typing that means: this is it.
pub(in crate::ui::params) const PAUSE: Duration = Duration::from_millis(800);

/// The widths of the fields.
pub(in crate::ui::params) const TEXT_WIDTH: f32 = 220.;

const NUMBER_WIDTH: f32 = 58.;

/// A field of several lines grows up to this many.
const AREA_ROWS: usize = 12;

/// The least height of one: about three lines.
const AREA_HEIGHT: f32 = 78.;

impl Field {
    pub(in crate::ui::params) fn new(
        param: &Param,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let stop = cx.focus_handle().tab_index(0).tab_stop(true);
        let (input, focus, changes) = match &param.control {
            Control::Area { placeholder, .. } => {
                let area =
                    cx.new(|cx| PromptInput::new(placeholder.clone(), cx).max_rows(AREA_ROWS));
                let changes = cx.subscribe_in(
                    &area,
                    window,
                    |this, _, event: &PromptInputEvent, window, cx| {
                        if matches!(event, PromptInputEvent::Changed) {
                            this.typed_more(window, cx);
                        }
                    },
                );
                let focus = area.focus_handle(cx);
                (FieldInput::Area(area), focus, changes)
            }
            control => {
                let line = cx.new(|cx| match control {
                    Control::Text { placeholder, code } => {
                        let line = TextInput::new(placeholder.clone(), cx);
                        if *code { line.code() } else { line }
                    }
                    _ => TextInput::new("", cx),
                });
                let changes =
                    cx.subscribe_in(&line, window, |this, _, event: &InputEvent, window, cx| {
                        if matches!(event, InputEvent::Changed) {
                            this.typed_more(window, cx);
                        }
                    });
                let focus = line.focus_handle(cx);
                (FieldInput::Line(line), focus, changes)
            }
        };
        let subscriptions = vec![
            changes,
            cx.on_blur(&focus, window, |this, window, cx| {
                this.commit(true, window, cx);
                this.own = false;
                cx.notify();
            }),
            cx.on_focus(&stop, window, |this, window, cx| this.enter(window, cx)),
            // The page is left with the text unsaved.
            cx.on_release_in(window, |this, window, cx| this.save_left(window, cx)),
        ];
        let field = Self {
            input,
            param: param.clone(),
            dirty: false,
            own: false,
            error: None,
            stop,
            saving: None,
            _subscriptions: subscriptions,
        };
        field.show(&param.value, cx);
        field
    }

    pub(in crate::ui::params) fn focus(&self, cx: &App) -> FocusHandle {
        match &self.input {
            FieldInput::Line(line) => line.focus_handle(cx),
            FieldInput::Area(area) => area.focus_handle(cx),
        }
    }

    /// The keyboard comes in: the whole text is selected, as in any form.
    pub(in crate::ui::params) fn enter(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus(cx));
        if let FieldInput::Line(line) = &self.input {
            line.update(cx, |line, cx| line.select_all(cx));
        }
    }

    /// The parameter as it is now. What the user types is not overwritten.
    pub(in crate::ui::params) fn follow(
        &mut self,
        param: &Param,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let moved = !same(&self.param.value, &param.value);
        let retold = self.param.control != param.control;
        self.param = param.clone();
        if retold
            && let (FieldInput::Line(line), Control::Text { placeholder, .. }) =
                (&self.input, &param.control)
        {
            line.update(cx, |line, cx| line.set_placeholder(placeholder.clone(), cx));
        }
        let typing = self.dirty || self.error.is_some();
        if typing || (self.focus(cx).is_focused(window) && (self.own || !moved)) {
            return;
        }
        self.show(&param.value, cx);
    }

    /// Back to the default: whatever was typed is forgotten.
    pub(in crate::ui::params) fn revert(&mut self, cx: &mut Context<Self>) {
        if let Some(default) = self.param.default.clone() {
            self.param.value = default;
        }
        self.dirty = false;
        self.own = false;
        self.error = None;
        self.saving = None;
        self.show(&self.param.value.clone(), cx);
        cx.notify();
    }

    fn show(&self, value: &Value, cx: &mut Context<Self>) {
        let text = match value {
            Value::String(text) => text.clone(),
            Value::Null => String::new(),
            other => other.to_string(),
        };
        if self.text(cx) == text {
            return;
        }
        match &self.input {
            FieldInput::Line(line) => line.update(cx, |line, cx| line.set_text(&text, cx)),
            FieldInput::Area(area) => area.update(cx, |area, cx| area.set_text(&text, cx)),
        }
    }

    fn text(&self, cx: &App) -> String {
        match &self.input {
            FieldInput::Line(line) => line.read(cx).text(),
            FieldInput::Area(area) => area.read(cx).text(),
        }
    }

    /// The value the text means; not a number — the text itself, which no number parameter takes.
    fn typed(&self, cx: &App) -> Value {
        let text = self.text(cx);
        match self.param.control {
            Control::Number { .. } => text
                .trim()
                .parse::<i64>()
                .map_or(Value::String(text), Value::from),
            _ => Value::String(text),
        }
    }

    fn typed_more(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if same(&self.typed(cx), &self.param.value) {
            // As it is in the settings: shown by the field itself, or typed back.
            self.dirty = false;
            self.saving = None;
            if self.error.take().is_some() {
                cx.notify();
            }
            return;
        }
        self.dirty = true;
        self.saving = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(PAUSE).await;
            this.update_in(cx, |this, window, cx| this.commit(false, window, cx))
                .ok();
        }));
    }

    /// Saves what was typed. `done` — the user has finished: a wrong value says what is wrong with it.
    fn commit(&mut self, done: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.saving = None;
        if !self.dirty {
            return;
        }
        let value = self.typed(cx);
        if let Some(error) = self.param.error(&value) {
            if done && self.error.as_ref() != Some(&error) {
                self.error = Some(error);
                cx.notify();
            }
            return;
        }
        self.dirty = false;
        self.own = true;
        self.error = None;
        cx.notify();
        save(self.param.clone(), value, window, cx);
    }

    fn save_left(&self, window: &mut Window, cx: &mut App) {
        let value = self.typed(cx);
        if self.dirty && self.param.error(&value).is_none() {
            save(self.param.clone(), value, window, cx);
        }
    }

    fn key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.modifiers.modified() {
            return;
        }
        match (event.keystroke.key.as_str(), &self.input) {
            ("enter", FieldInput::Line(_)) => self.commit(true, window, cx),
            ("enter", FieldInput::Area(area)) => {
                area.update(cx, |area, cx| area.insert("\n", cx));
            }
            (key @ ("up" | "down"), FieldInput::Line(line)) => {
                let Some(next) = self.stepped(key == "up", cx) else {
                    return;
                };
                line.update(cx, |line, cx| line.set_text(&next.to_string(), cx));
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    /// The whole number next to the one typed, within the limits.
    fn stepped(&self, more: bool, cx: &App) -> Option<i64> {
        let Control::Number { min, max, .. } = self.param.control else {
            return None;
        };
        let now = self.typed(cx).as_i64()?;
        let next = if more {
            now.saturating_add(1)
        } else {
            now.saturating_sub(1)
        };
        Some(next.clamp(min, max))
    }
}

/// Saves after the current update: the page may be the one being changed.
pub(in crate::ui::params) fn save(param: Param, value: Value, window: &mut Window, cx: &mut App) {
    window.defer(cx, move |window, cx| {
        param.set(&value, window, cx);
        window.refresh();
    });
}

/// The field with what goes with it (a number's unit); `wide` — over the whole width.
pub(in crate::ui::params) fn field(
    state: &Entity<Field>,
    wide: bool,
    window: &Window,
    cx: &App,
) -> Div {
    let ui = Theme::ui(cx);
    let field = state.read(cx);
    let stop = field.stop.clone();
    let wrong = field.error.is_some();
    let frame = back_from(div().relative(), stop.clone())
        .child(div().absolute().size_0().track_focus(&stop))
        .on_key_down({
            let state = state.clone();
            move |event, window, cx| state.update(cx, |field, cx| field.key(event, window, cx))
        });
    // The field's own border turns accent; a wrong value's one is drawn over it, hence after it.
    let wrong = wrong.then(|| {
        div()
            .absolute()
            .inset_0()
            .rounded(px(ui::RADIUS_SM))
            .border_1()
            .border_color(ui.error)
    });
    let unit = |unit: SharedString| {
        div()
            .flex_none()
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.text_muted)
            .child(unit)
    };
    match (&field.input, &field.param.control) {
        (FieldInput::Line(line), Control::Number { unit: name, .. }) => div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                frame
                    .w(px(NUMBER_WIDTH))
                    .child(line.clone())
                    .children(wrong),
            )
            .when(!name.is_empty(), |row| row.child(unit(name.clone()))),
        (FieldInput::Line(line), _) if wide => frame.w_full().child(line.clone()).children(wrong),
        (FieldInput::Line(line), _) => frame.w(px(TEXT_WIDTH)).child(line.clone()).children(wrong),
        (FieldInput::Area(area), _) => frame
            .w_full()
            .child(area_frame(area, window, cx))
            .children(wrong),
    }
}

/// A field of several lines has no frame of its own.
fn area_frame(area: &Entity<PromptInput>, window: &Window, cx: &App) -> AnyElement {
    let ui = Theme::ui(cx);
    let focus = area.focus_handle(cx);
    let focused = focus.is_focused(window);
    let frame = div()
        .w_full()
        .min_h(px(AREA_HEIGHT))
        .px(px(9.))
        .py(px(6.))
        .rounded(px(ui::RADIUS_SM))
        .border_1()
        .bg(ui.input_background)
        // Under the last line too.
        .on_mouse_down(gpui::MouseButton::Left, move |_, window, _| {
            window.focus(&focus);
        })
        .child(area.clone());
    ui::focus_field(frame, "area", focused, ui).into_any_element()
}
