use gpui::prelude::*;
use gpui::{App, Context, Div, Entity, Focusable as _, KeyDownEvent, Window, div, px};
use serde_json::Value;

use crate::components as ui;
use crate::i18n::tr;
use crate::icons::{IconName, icon};
use crate::input::{InputEvent, TextInput};
use crate::params::{Control, Param, same};
use crate::theme::{self, Theme};
use crate::ui::params::implementations::field::{PAUSE, save};
use crate::ui::params::implementations::keys::back_from;
use crate::ui::params::{ListField, ListItem};

/// The fields of a list are not wider.
const WIDTH: f32 = 420.;

impl ListField {
    pub(in crate::ui::params) fn new(
        param: &Param,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut list = Self {
            items: Vec::new(),
            next: 0,
            param: param.clone(),
            dirty: false,
            error: None,
            saving: None,
            _release: cx.on_release_in(window, |this, window, cx| {
                let value = this.typed(cx);
                if this.dirty && this.param.error(&value).is_none() {
                    save(this.param.clone(), value, window, cx);
                }
            }),
        };
        list.show(&param.value, window, cx);
        list
    }

    /// The parameter as it is now; the strings being typed are not overwritten.
    pub(in crate::ui::params) fn follow(
        &mut self,
        param: &Param,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let moved = !same(&self.param.value, &param.value);
        self.param = param.clone();
        if moved && !self.dirty && self.error.is_none() && !same(&self.typed(cx), &self.param.value)
        {
            self.show(&param.value, window, cx);
        }
    }

    pub(in crate::ui::params) fn revert(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(default) = self.param.default.clone() {
            self.param.value = default;
        }
        self.dirty = false;
        self.error = None;
        self.saving = None;
        self.show(&self.param.value.clone(), window, cx);
        cx.notify();
    }

    fn show(&mut self, value: &Value, window: &mut Window, cx: &mut Context<Self>) {
        self.items.clear();
        for text in value.as_array().into_iter().flatten() {
            self.push(text.as_str().unwrap_or_default(), window, cx);
        }
    }

    fn push(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<TextInput> {
        let placeholder = match &self.param.control {
            Control::List { placeholder } => placeholder.clone(),
            _ => Default::default(),
        };
        let input = cx.new(|cx| {
            let mut input = TextInput::new(placeholder, cx).code();
            input.set_text(text, cx);
            input
        });
        let changed = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::Changed) {
                this.typed_more(window, cx);
            }
        });
        let focus = input.focus_handle(cx);
        let left = cx.on_blur(&focus, window, |this, window, cx| {
            this.commit(true, window, cx);
        });
        let stop = cx.focus_handle().tab_index(0).tab_stop(true);
        let entered = cx.on_focus(&stop, window, move |_, window, _| window.focus(&focus));
        self.items.push(ListItem {
            number: self.next,
            input: input.clone(),
            stop,
            _subscriptions: [changed, left, entered],
        });
        self.next += 1;
        input
    }

    /// The strings without the empty ones: a string just added is not a value yet.
    fn typed(&self, cx: &App) -> Value {
        self.items
            .iter()
            .map(|item| item.input.read(cx).text().trim().to_string())
            .filter(|text| !text.is_empty())
            .collect()
    }

    fn typed_more(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.dirty = !same(&self.typed(cx), &self.param.value);
        self.saving = self.dirty.then(|| {
            cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(PAUSE).await;
                this.update_in(cx, |this, window, cx| this.commit(false, window, cx))
                    .ok();
            })
        });
        if !self.dirty && self.error.take().is_some() {
            cx.notify();
        }
    }

    fn commit(&mut self, done: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.saving = None;
        if !self.dirty {
            return;
        }
        let value = self.typed(cx);
        if let Some(error) = self.param.error(&value) {
            if done {
                self.error = Some(error);
                cx.notify();
            }
            return;
        }
        self.dirty = false;
        self.error = None;
        cx.notify();
        save(self.param.clone(), value, window, cx);
    }

    fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.push("", window, cx);
        window.focus(&input.focus_handle(cx));
        cx.notify();
    }

    fn remove(&mut self, number: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.items.retain(|item| item.number != number);
        self.typed_more(window, cx);
        self.commit(true, window, cx);
        cx.notify();
    }
}

/// A field for each string with a button that removes it, and Add under them.
pub(in crate::ui::params) fn list(state: &Entity<ListField>, cx: &App) -> Div {
    let ui = Theme::ui(cx);
    let on_state = |act: fn(&mut ListField, &mut Window, &mut Context<ListField>)| {
        let state = state.clone();
        move |window: &mut Window, cx: &mut App| {
            state.update(cx, |list, cx| act(list, window, cx));
        }
    };
    let items = state.read(cx).items.iter().map(|item| {
        let number = item.number;
        let remove = state.clone();
        let item = div()
            .flex_1()
            .min_w_0()
            .max_w(px(WIDTH))
            .flex()
            .items_center()
            .gap_1p5()
            .child(
                back_from(div().relative(), item.stop.clone())
                    .flex_1()
                    .min_w_0()
                    .child(div().absolute().size_0().track_focus(&item.stop))
                    .child(item.input.clone()),
            )
            .child(
                ui::icon_button(("remove", number), IconName::Minus, ui)
                    .tooltip(ui::tooltip(tr("Remove"), None))
                    .on_click(move |_, window, cx| {
                        remove.update(cx, |list, cx| list.remove(number, window, cx));
                    }),
            );
        // The limit is a share of a line: on a full-width item the field kept the width before it.
        div().w_full().flex().child(item)
    });
    let empty = state.read(cx).items.is_empty();
    let (add, enter) = (on_state(ListField::add), on_state(ListField::add));
    div()
        .w_full()
        .flex()
        .flex_col()
        .items_start()
        .gap_1p5()
        // ↵ in a string goes to a new one.
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            if event.keystroke.key == "enter" && !event.keystroke.modifiers.modified() {
                enter(window, cx);
                cx.stop_propagation();
            }
        })
        .children(items)
        .when(empty, |list| {
            list.child(
                div()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(tr("The list is empty")),
            )
        })
        .child(
            ui::text_button("add", "", false, ui)
                .pl(px(5.))
                .gap_1p5()
                .child(icon(IconName::Plus, ui.text_muted).size(px(13.)))
                .child(tr("Add"))
                .on_click(move |_, window, cx| add(window, cx)),
        )
}
