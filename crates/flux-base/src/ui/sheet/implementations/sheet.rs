use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Div, FocusHandle, FontWeight, SharedString, Window, div, px,
};

use crate::components as ui;
use crate::i18n::tr;
use crate::icons::{IconName, icon};
use crate::theme::{Theme, UiColors};
use crate::ui::sheet::implementations::walking::{SHEET, walked};
use crate::ui::sheet::{OnClick, Sheet, SheetButton, SheetTone};

/// The width of a dialog, of one with long names or a list in it, and of one with two panes.
pub const WIDTH: f32 = 440.;
pub const MIDDLE: f32 = 540.;
pub const WIDE: f32 = 920.;

/// The size of the mark before a dialog's title.
pub const MARK: f32 = 19.;

/// Between a dialog and the sides of the window.
const MARGIN: f32 = 20.;

/// Between the parts of the body.
const GAP: f32 = 10.;

impl Sheet {
    pub fn new(icon: IconName, title: impl Into<SharedString>) -> Self {
        Self {
            icon,
            title: title.into(),
            tone: SheetTone::default(),
            width: WIDTH,
            keys: None,
            body: Vec::new(),
            aside: None,
            buttons: Vec::new(),
            on_close: None,
        }
    }

    /// The dialog's key context, for the keys it binds itself, and its focus. The view's `focus_handle` is this one,
    /// or its field's.
    pub fn keys(mut self, context: &'static str, focus: &FocusHandle) -> Self {
        self.keys = Some((context, focus.clone()));
        self
    }

    pub fn tone(mut self, tone: SheetTone) -> Self {
        self.tone = tone;
        self
    }

    /// [`WIDTH`] unless said otherwise; a narrow window makes the dialog narrower.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// The next part of the body.
    pub fn child(mut self, part: impl IntoElement) -> Self {
        self.body.push(part.into_any_element());
        self
    }

    pub fn children<E: IntoElement>(mut self, parts: impl IntoIterator<Item = E>) -> Self {
        self.body
            .extend(parts.into_iter().map(IntoElement::into_any_element));
        self
    }

    /// What stands at the left end of the strip of buttons and isn't a button: a check, a hint.
    pub fn aside(mut self, aside: impl IntoElement) -> Self {
        self.aside = Some(aside.into_any_element());
        self
    }

    /// The next button, from left to right: the main one goes last.
    pub fn button(mut self, button: SheetButton) -> Self {
        self.buttons.push(button);
        self
    }

    /// The way out: the ✕ and a button that says the same ("Cancel"; "Close" where there is nothing to cancel).
    pub fn cancel(
        self,
        label: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        let on_click: OnClick = Rc::new(on_click);
        let pressed = on_click.clone();
        self.on_close(move |event, window, cx| on_click(event, window, cx))
            .button(SheetButton::new(label, move |event, window, cx| {
                pressed(event, window, cx)
            }))
    }

    /// Only the ✕.
    pub fn on_close(
        mut self,
        on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_close = Some(Rc::new(on_close));
        self
    }

    /// The dialog; its view adds the handlers of its own keys.
    pub fn draw(mut self, window: &Window, cx: &App) -> Div {
        let ui = Theme::ui(cx);
        // While neither a field nor a control has the focus, ↵ is the main button's.
        if let Some((_, focus)) = &self.keys
            && focus.is_focused(window)
            && let Some(main) = self.buttons.iter_mut().find(|button| button.main)
        {
            main.ring = main.enabled;
        }
        let room = f32::from(window.viewport_size().width) - 2. * MARGIN;
        let head = self.head(ui);
        let body = div()
            .id("sheet-body")
            .w_full()
            .min_h_0()
            .overflow_y_scroll()
            .px_5()
            .pt(px(6.))
            .pb(px(14.))
            .flex()
            .flex_col()
            .gap(px(GAP))
            .text_size(px(13.))
            // The parts keep their height: what doesn't fit scrolls.
            .children(
                std::mem::take(&mut self.body)
                    .into_iter()
                    .map(|part| div().w_full().flex_none().child(part)),
            );
        let foot = self.foot(ui);
        let frame = ui::window(ui)
            .w(px(self.width.min(room)))
            .max_h(px(ui::dialog_height(f32::MAX, window)))
            // Clicks on the dialog stay on it.
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(head)
            .child(body)
            .children(foot);
        match self.keys {
            None => frame,
            Some((context, focus)) => walked(
                frame
                    .key_context(format!("{SHEET} {context}").as_str())
                    .track_focus(&focus),
                &focus,
            ),
        }
    }

    fn head(&self, ui: UiColors) -> Div {
        let close = self.on_close.clone().map(|on_close| {
            ui::icon_button("sheet-close", IconName::Close, ui)
                .tooltip(ui::tooltip(tr("Close"), Some("⎋".into())))
                .on_click(move |event, window, cx| on_close(event, window, cx))
                .into_any_element()
        });
        let mark = icon(self.icon, self.tone.color(ui)).size(px(MARK));
        head(mark, &self.title, close)
    }

    fn foot(&mut self, ui: UiColors) -> Option<Div> {
        let aside = self.aside.take();
        if aside.is_none() && self.buttons.is_empty() {
            return None;
        }
        let stops = self.keys.is_some();
        let (left, right): (Vec<_>, Vec<_>) = std::mem::take(&mut self.buttons)
            .into_iter()
            .partition(|button| button.left);
        let drawn = |buttons: Vec<SheetButton>| -> Vec<AnyElement> {
            buttons
                .into_iter()
                .map(|button| button.draw(stops, ui))
                .collect()
        };
        Some(
            div()
                .flex_none()
                .w_full()
                .px_4()
                .py_3()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_end()
                .gap_2()
                .border_t_1()
                .border_color(ui.divider)
                .children(drawn(left))
                .children(aside)
                .child(div().flex_1())
                .children(drawn(right)),
        )
    }
}

/// The head of a dialog: its mark ([`MARK`] across), the title, the ✕. For a dialog that isn't put together by
/// [`Sheet`] too: a plugin's.
pub fn head(mark: impl IntoElement, title: &SharedString, close: Option<AnyElement>) -> Div {
    div()
        .flex_none()
        .w_full()
        .min_h(px(55.))
        .pl_5()
        .pr(px(15.))
        .pt(px(14.))
        .pb(px(8.))
        .flex()
        .items_center()
        .gap(px(10.))
        .child(div().flex_none().child(mark))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(16.5))
                .line_height(px(21.5))
                .font_weight(FontWeight::SEMIBOLD)
                .child(whole_words(title)),
        )
        .children(close)
}

/// A name longer than this may be parted from the quotes around it by the wrapping of a line.
const LONG_WORD: usize = 16;

/// The longest word a line of the title takes whole.
const WIDEST_WORD: usize = 34;

/// The title's text; with a long name in it (a branch) — word by word, so that the closing quote and
/// the question mark never go to the next line without it.
fn whole_words(text: &SharedString) -> AnyElement {
    if text
        .split(' ')
        .all(|word| word.chars().count() <= LONG_WORD)
    {
        return text.clone().into_any_element();
    }
    let words = text.split(' ').map(|word| {
        div()
            .whitespace_nowrap()
            .child(shortened(word, WIDEST_WORD))
    });
    div()
        .flex()
        .flex_wrap()
        .gap_x(px(4.5))
        .children(words)
        .into_any_element()
}

/// `word` without its middle when it has more than `most` characters: a branch is told by both ends.
fn shortened(word: &str, most: usize) -> String {
    let count = word.chars().count();
    if count <= most {
        return word.to_string();
    }
    let head = most / 2;
    let tail = most - head - 1;
    let start: String = word.chars().take(head).collect();
    let end: String = word.chars().skip(count - tail).collect();
    format!("{start}…{end}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_name_keeps_both_ends_and_what_follows_it() {
        assert_eq!(shortened("«main»?", 34), "«main»?");
        let long = "«feature/очень-длинное-имя-ветки-про-палитру»?";
        let short = shortened(long, 20);
        assert_eq!(short.chars().count(), 20);
        assert!(short.starts_with("«feature/") && short.ends_with("палитру»?"));
    }
}
