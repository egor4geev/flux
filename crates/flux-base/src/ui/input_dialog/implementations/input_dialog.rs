use gpui::prelude::*;
use gpui::{
    App, ClickEvent, Context, DismissEvent, EventEmitter, FocusHandle, Focusable, Render,
    SharedString, Window,
};

use crate::i18n::tr;
use crate::icons::IconName;
use crate::input::{InputEvent, TextInput};
use crate::theme::Theme;
use crate::ui::input_dialog::{Confirm, Dismiss, InputDialog};
use crate::ui::sheet::{self, Sheet, SheetButton};

impl EventEmitter<DismissEvent> for InputDialog {}

impl InputDialog {
    /// `label` — what the text is ("Branch name"), over the field.
    pub fn new(
        icon: IconName,
        title: impl Into<SharedString>,
        label: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| TextInput::new("", cx).code().in_dialog());
        let subscription = cx.subscribe_in(&input, window, |this, _, event, _, cx| match event {
            InputEvent::Changed => {
                this.edited = true;
                this.check(cx);
            }
        });
        // The dialog passes the focus on to its field: when it opens and after a click beside the controls.
        let focus = cx.focus_handle();
        cx.on_focus(&focus, window, |this, window, cx| {
            window.focus(&this.input.focus_handle(cx))
        })
        .detach();
        let field = input.focus_handle(cx);
        window.defer(cx, move |window, _| window.focus(&field));
        Self {
            icon,
            title: title.into(),
            note: None,
            label: label.into(),
            input,
            focus,
            checkboxes: Vec::new(),
            confirm_label: tr("OK").into(),
            validate: None,
            on_confirm: None,
            error: None,
            edited: false,
            _subscription: subscription,
        }
    }

    /// What the empty field says: how such a text looks ("feature/…").
    pub fn placeholder(self, placeholder: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        self.input
            .update(cx, |input, cx| input.set_placeholder(placeholder, cx));
        self
    }

    /// A line over the field about what the dialog works with; `names` in it stand out.
    pub fn note(mut self, text: impl Into<SharedString>, names: &[&str]) -> Self {
        let names = names.iter().map(|name| name.to_string().into()).collect();
        self.note = Some((text.into(), names));
        self
    }

    /// The initial text, all of it selected.
    pub fn text(self, text: &str, cx: &mut Context<Self>) -> Self {
        self.input.update(cx, |input, cx| {
            input.set_text(text, cx);
            input.select_all(cx);
        });
        self
    }

    pub fn checkbox(mut self, label: impl Into<SharedString>, checked: bool) -> Self {
        self.checkboxes.push((label.into(), checked));
        self
    }

    pub fn confirm_label(mut self, label: impl Into<SharedString>) -> Self {
        self.confirm_label = label.into();
        self
    }

    /// What is wrong with a text (and the checkboxes' state), if anything.
    pub fn validate(
        mut self,
        validate: impl Fn(&str, &[bool], &App) -> Result<(), SharedString> + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        self.validate = Some(Box::new(validate));
        self.check(cx);
        self
    }

    /// What to do with the text (trimmed) and the checkboxes.
    pub fn on_confirm(
        mut self,
        on_confirm: impl FnOnce(String, Vec<bool>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_confirm = Some(Box::new(on_confirm));
        self
    }

    fn values(&self) -> Vec<bool> {
        self.checkboxes
            .iter()
            .map(|(_, checked)| *checked)
            .collect()
    }

    fn check(&mut self, cx: &mut Context<Self>) {
        let text = self.input.read(cx).text();
        let values = self.values();
        self.error = match &self.validate {
            Some(validate) => validate(text.trim(), &values, cx).err(),
            None => None,
        };
        cx.notify();
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.check(cx);
        if self.error.is_some() {
            self.edited = true;
            return cx.notify();
        }
        let text = self.input.read(cx).text().trim().to_string();
        let values = self.values();
        cx.emit(DismissEvent);
        if let Some(on_confirm) = self.on_confirm.take() {
            on_confirm(text, values, window, cx);
        }
    }

    fn toggle(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some((_, checked)) = self.checkboxes.get_mut(index) {
            *checked = !*checked;
        }
        self.check(cx);
    }
}

impl Focusable for InputDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for InputDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let error = self.error.clone().filter(|_| self.edited);
        let checks: Vec<_> = self
            .checkboxes
            .iter()
            .enumerate()
            .map(|(index, (label, checked))| {
                sheet::check(
                    ("input-dialog-check", index),
                    label.clone(),
                    None,
                    *checked,
                    ui,
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle(index, cx)))
            })
            .collect();
        let note = self.note.as_ref().map(|(text, names)| {
            let names: Vec<&str> = names.iter().map(|name| name.as_ref()).collect();
            sheet::note(text.clone(), &names, ui)
        });
        Sheet::new(self.icon, self.title.clone())
            .keys("InputDialog", &self.focus)
            .children(note)
            .child(sheet::field(
                self.label.clone(),
                self.input.clone(),
                error,
                ui,
            ))
            .children(checks)
            .cancel(
                tr("Cancel"),
                cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(DismissEvent)),
            )
            .button(
                SheetButton::main(
                    self.confirm_label.clone(),
                    cx.listener(|this, _: &ClickEvent, window, cx| this.confirm(window, cx)),
                )
                .enabled(self.error.is_none()),
            )
            .draw(window, cx)
            .on_action(cx.listener(|this, _: &Confirm, window, cx| this.confirm(window, cx)))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
    }
}
