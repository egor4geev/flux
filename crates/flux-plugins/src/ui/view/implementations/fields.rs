use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::{Look, TextFieldSpec};

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Context, CursorStyle, ElementId, Entity, FocusHandle, Focusable, SharedString,
    Window, div, px,
};

use crate::base::components as ui;
use crate::base::icons::IconName;
use crate::base::input::{InputEvent, TextInput};
use crate::base::prompt_input::{PromptInput, PromptInputEvent};
use crate::base::theme::Theme;
use crate::i18n::tr;
use crate::model::view::next_field;
use crate::ui::view::{
    CancelField, FIELD_CONTEXT, Field, FieldInput, LINES_CONTEXT, NewLine, PluginView, SubmitField,
};

/// A multi-line field grows with its text up to this many rows, then scrolls.
const MAX_FIELD_ROWS: usize = 6;

/// So many of the last typed texts are remembered until the plugin answers.
const HEARD: usize = 64;

impl PluginView {
    pub(in crate::ui::view) fn sync_field(
        &mut self,
        id: &str,
        spec: &TextFieldSpec,
        look: Option<Look>,
        cx: &mut Context<Self>,
    ) {
        // A field that became multi-line (or single-line), a password (or plain), or another part
        // of the page is made anew.
        if self.fields.get(id).is_some_and(|field| {
            field.input.multiline() != spec.multiline
                || field.secret != spec.secret
                || field.look != look
        }) {
            self.fields.remove(id);
        }
        if let Some(field) = self.fields.get_mut(id) {
            if field.plugin_text != spec.text {
                field.plugin_text = spec.text.clone();
                if answers_typing(&mut field.heard, &spec.text) {
                    return;
                }
                field.echo = Some(spec.text.clone());
                field.input.set_text(&spec.text, cx);
            }
            return;
        }
        let placeholder: SharedString = spec.placeholder.clone().unwrap_or_default().into();
        let element = id.to_string();
        let (input, subscription) = if spec.multiline {
            let input = cx.new(|cx| {
                let input = PromptInput::new(placeholder, cx);
                match look {
                    Some(Look::Paper) => input.page(),
                    _ => input.max_rows(MAX_FIELD_ROWS),
                }
            });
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
                let input = match look {
                    Some(Look::Search) => input.icon(IconName::Search),
                    Some(Look::Name) => input.title(),
                    Some(Look::Landscape) => input.in_dialog(),
                    _ => input,
                };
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
                look,
                secret: spec.secret,
                plugin_text: spec.text.clone(),
                echo: Some(spec.text.clone()),
                heard: Vec::new(),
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
        if field.heard.len() == HEARD {
            field.heard.remove(0);
        }
        field.heard.push(text.clone());
        self.emit(element, UiEvent::Changed(text), cx);
    }

    /// ↵: in a search over a list, the row chosen with ↑↓ opens.
    pub(in crate::ui::view) fn submit_field(&mut self, id: &str, cx: &mut Context<Self>) {
        let search = self.is_search(id);
        if search && let Some((tree, key)) = self.chosen_row() {
            return self.emit(&tree, UiEvent::Activated(key), cx);
        }
        if let Some(field) = self.fields.get(id) {
            let text = field.input.text(cx);
            self.emit(id, UiEvent::Submitted(text), cx);
        }
    }

    fn is_search(&self, id: &str) -> bool {
        self.fields
            .get(id)
            .is_some_and(|field| field.look == Some(Look::Search))
    }

    /// The row chosen in the list the keys work on.
    fn chosen_row(&self) -> Option<(String, String)> {
        let id = self.active_tree.as_ref()?;
        let key = self.trees.get(id)?.selected.clone()?;
        Some((id.clone(), key))
    }

    /// Empties a search, as if the user had: false — it is empty, or isn't one.
    pub(in crate::ui::view) fn clear_search(&mut self, id: &str, cx: &mut Context<Self>) -> bool {
        if !self.is_search(id) {
            return false;
        }
        let Some(field) = self
            .fields
            .get(id)
            .filter(|field| !field.input.text(cx).is_empty())
        else {
            return false;
        };
        field.input.set_text("", cx);
        true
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

    /// A field: one line of it, or several.
    pub(in crate::ui::view) fn render_field(&self, id: &str, cx: &mut Context<Self>) -> AnyElement {
        let Some(field) = self.fields.get(id) else {
            return div().into_any_element();
        };
        match &field.input {
            FieldInput::Line(input) => {
                let element = id.to_string();
                let cancelled = element.clone();
                let clear = (field.look == Some(Look::Search) && !input.read(cx).is_empty())
                    .then(|| self.render_clear(id, cx));
                // In a row, as the project search query: the field takes the row's width.
                div()
                    .key_context(FIELD_CONTEXT)
                    .relative()
                    .w_full()
                    .flex()
                    .items_center()
                    .on_action(cx.listener(move |this, _: &SubmitField, _, cx| {
                        this.submit_field(&element, cx)
                    }))
                    .on_action(cx.listener(move |this, _: &CancelField, _, cx| {
                        this.cancel_field(&cancelled, cx)
                    }))
                    .child(div().flex_1().min_w_0().flex().child(input.clone()))
                    .children(clear)
                    .into_any_element()
            }
            FieldInput::Lines(input) if field.look == Some(Look::Paper) => {
                self.render_paper(id, input, cx)
            }
            FieldInput::Lines(input) => self.render_lines(id, input, cx),
        }
    }

    /// × at the end of a search with a text.
    fn render_clear(&self, id: &str, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let element = id.to_string();
        let button = ElementId::Name(format!("plugin-clear-{id}").into());
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .right(px(3.))
            .flex()
            .items_center()
            .child(
                ui::icon_button(button, IconName::Close, ui)
                    .size(px(24.))
                    .bg(ui.input_background)
                    .tooltip(ui::tooltip(tr("Clear"), None))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.clear_search(&element, cx);
                    })),
            )
            .into_any_element()
    }

    /// The text of a page (API 0.12): no box, as tall as the room it has.
    fn render_paper(
        &self,
        id: &str,
        input: &Entity<PromptInput>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (submit, line) = (id.to_string(), id.to_string());
        let focus = input.focus_handle(cx);
        div()
            .id(ElementId::Name(format!("plugin-paper-{id}").into()))
            .key_context(LINES_CONTEXT)
            .size_full()
            .min_h_0()
            .flex()
            .flex_col()
            .cursor(CursorStyle::IBeam)
            .on_click(move |_, window, _| window.focus(&focus))
            .on_action(
                cx.listener(move |this, _: &SubmitField, _, cx| this.submit_field(&submit, cx)),
            )
            .on_action(cx.listener(move |this, _: &NewLine, _, cx| this.new_line(&line, cx)))
            .child(input.clone())
            .into_any_element()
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

/// The plugin's `text` is one the user typed a moment ago (it draws its view for each letter, while
/// the next ones come): nothing to put into the field. An empty one empties it — a message is sent.
fn answers_typing(heard: &mut Vec<String>, text: &str) -> bool {
    match heard.iter().position(|typed| typed == text) {
        Some(at) if !text.is_empty() => {
            heard.drain(..=at);
            true
        }
        _ => {
            heard.clear();
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::answers_typing;

    #[test]
    fn a_late_answer_leaves_what_is_typed() {
        let mut heard = ["f", "fl", "flu"].map(String::from).to_vec();
        assert!(answers_typing(&mut heard, "f"));
        assert!(answers_typing(&mut heard, "flu"));
        assert!(heard.is_empty());
        // The plugin's own text, and the empty one after a message is sent.
        heard.push("flu".into());
        assert!(!answers_typing(&mut heard, "other"));
        let mut heard = ["", "a"].map(String::from).to_vec();
        assert!(!answers_typing(&mut heard, ""));
    }
}
