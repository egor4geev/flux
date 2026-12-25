use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::TextFieldSpec;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, CursorStyle, ElementId, Entity, FocusHandle, Focusable, SharedString,
    Window, div, px,
};

use crate::base::components as ui;
use crate::base::input::{InputEvent, TextInput};
use crate::base::prompt_input::{PromptInput, PromptInputEvent};
use crate::base::theme::Theme;
use crate::model::view::next_field;
use crate::ui::view::{Field, FieldInput, LINES_CONTEXT, NewLine, PluginView, SubmitField};

/// A multi-line field grows with its text up to this many rows, then scrolls.
const MAX_FIELD_ROWS: usize = 6;

impl PluginView {
    pub(in crate::ui::view) fn sync_field(
        &mut self,
        id: &str,
        spec: &TextFieldSpec,
        cx: &mut Context<Self>,
    ) {
        // A field that became multi-line (or single-line), or a password (or plain), is made
        // anew.
        if self.fields.get(id).is_some_and(|field| {
            field.input.multiline() != spec.multiline || field.secret != spec.secret
        }) {
            self.fields.remove(id);
        }
        if let Some(field) = self.fields.get_mut(id) {
            if field.plugin_text != spec.text {
                field.plugin_text = spec.text.clone();
                field.echo = Some(spec.text.clone());
                field.input.set_text(&spec.text, cx);
            }
            return;
        }
        let placeholder: SharedString = spec.placeholder.clone().unwrap_or_default().into();
        let element = id.to_string();
        let (input, subscription) = if spec.multiline {
            let input = cx.new(|cx| PromptInput::new(placeholder, cx).max_rows(MAX_FIELD_ROWS));
            input.update(cx, |input, cx| input.set_text(&spec.text, cx));
            let subscription = cx.subscribe(&input, move |this, input, event, cx| {
                if matches!(event, PromptInputEvent::Changed) {
                    let text = input.read(cx).text();
                    this.field_changed(&element, text, cx);
                }
            });
            (FieldInput::Lines(input), subscription)
        } else {
            let (code, secret) = (spec.code, spec.secret);
            let input = cx.new(|cx| {
                let input = TextInput::new(placeholder, cx);
                let input = if code { input.code() } else { input };
                if secret { input.masked() } else { input }
            });
            input.update(cx, |input, cx| input.set_text(&spec.text, cx));
            let subscription = cx.subscribe(&input, move |this, input, _: &InputEvent, cx| {
                let text = input.read(cx).text();
                this.field_changed(&element, text, cx);
            });
            (FieldInput::Line(input), subscription)
        };
        self.fields.insert(
            id.to_string(),
            Field {
                input,
                secret: spec.secret,
                plugin_text: spec.text.clone(),
                echo: Some(spec.text.clone()),
                _subscription: subscription,
            },
        );
    }

    /// The text of a field changed: the plugin hears it, unless the view itself put it there.
    fn field_changed(&mut self, element: &str, text: String, cx: &mut Context<Self>) {
        let Some(field) = self.fields.get_mut(element) else {
            return;
        };
        if field.echo.take().is_some_and(|echo| echo == text) {
            return;
        }
        self.emit(element, UiEvent::Changed(text), cx);
    }

    pub(in crate::ui::view) fn submit_field(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(field) = self.fields.get(id) {
            let text = field.input.text(cx);
            self.emit(id, UiEvent::Submitted(text), cx);
        }
    }

    /// ⇥ (⇧⇥ — `forward` false): the next (previous) text field of the view, in the order of
    /// the elements, takes the keyboard; from outside the fields — the first (the last).
    pub fn focus_field_step(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let order = self.field_order(cx);
        if order.is_empty() {
            return;
        }
        let current = order
            .iter()
            .position(|handle| handle.contains_focused(window, cx));
        let next = next_field(current, forward, order.len());
        window.focus(&order[next]);
        cx.notify();
    }

    /// The text fields' focus handles in the order of the view's elements.
    fn field_order(&self, cx: &App) -> Vec<FocusHandle> {
        let Some(view) = &self.view else {
            return Vec::new();
        };
        view.elements
            .iter()
            .filter_map(|element| self.fields.get(&element.id))
            .map(|field| field.input.focus_handle(cx))
            .collect()
    }

    /// The view's first text field takes the keyboard (a dialog that opens, API 0.5); false when
    /// the view has none.
    pub fn focus_first_field(&self, window: &mut Window, cx: &App) -> bool {
        match self.field_order(cx).first() {
            Some(handle) => {
                window.focus(handle);
                true
            }
            None => false,
        }
    }

    /// ↵ in a multi-line field: a line break at the caret.
    pub(in crate::ui::view) fn new_line(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(Field {
            input: FieldInput::Lines(input),
            ..
        }) = self.fields.get(id)
        {
            input.update(cx, |input, cx| input.insert("\n", cx));
        }
    }

    /// A multi-line field (API 0.3): a box like a text field's around the growing input; its focus
    /// ring comes in and fades out as a text field's does ([`ui::focus_field`]).
    pub(in crate::ui::view) fn render_lines(
        &self,
        id: &str,
        input: &Entity<PromptInput>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let focused = self.focused_field.as_deref() == Some(id);
        let (submit, line) = (id.to_string(), id.to_string());
        let focus = input.focus_handle(cx);
        let field = div()
            .id(ElementId::Name(format!("plugin-lines-{id}").into()))
            .key_context(LINES_CONTEXT)
            .w_full()
            .px_2p5()
            .py(px(6.))
            .rounded(px(ui::RADIUS_MD))
            .bg(ui.input_background)
            .border_1()
            .when(!focused, |field| {
                field.hover(move |style| style.border_color(ui.elevated_border))
            })
            .cursor(CursorStyle::IBeam)
            // A click on the box's padding puts the caret into the field.
            .on_click(move |_, window, _| window.focus(&focus))
            .on_action(
                cx.listener(move |this, _: &SubmitField, _, cx| this.submit_field(&submit, cx)),
            )
            .on_action(cx.listener(move |this, _: &NewLine, _, cx| this.new_line(&line, cx)))
            .child(input.clone());
        let ring = ElementId::Name(format!("plugin-lines-focus-{id}").into());
        ui::focus_field(field, ring, focused, ui).into_any_element()
    }
}
