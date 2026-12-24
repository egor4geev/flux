//! What stands in a dialog's body: its text, a pair of names, a field, a short list.

use std::ops::Range;

use gpui::prelude::*;
use gpui::{
    AnyElement, Div, ElementId, FontWeight, HighlightStyle, SharedString, Stateful, StyledText,
    div, px,
};

use crate::components as ui;
use crate::icons::{IconName, icon};
use crate::motion;
use crate::theme::UiColors;

/// The second size of a dialog's text: labels, notes, the rows of a list.
const SMALL: f32 = 12.5;

/// A list in a dialog scrolls beyond this height.
const LIST_HEIGHT: f32 = 170.;

const LIST_ROW: f32 = 30.;

/// What the dialog says: a paragraph.
pub fn text(text: impl Into<SharedString>, ui: UiColors) -> Div {
    div()
        .w_full()
        .line_height(px(20.))
        .text_color(ui.text_soft)
        .child(text.into())
}

/// A quiet line about what the dialog works with; `strong` are the names in it that stand out ("3 commits: **main**
/// onto **3c91e5a**"), in the order they come.
pub fn note(text: impl Into<SharedString>, strong: &[&str], ui: UiColors) -> Div {
    let text = text.into();
    let style = HighlightStyle {
        color: Some(ui.foreground),
        font_weight: Some(FontWeight::MEDIUM),
        ..Default::default()
    };
    let names = places(&text, strong)
        .into_iter()
        .map(|place| (place, style));
    div()
        .w_full()
        .text_size(px(SMALL))
        .line_height(px(18.))
        .text_color(ui.text_muted)
        .child(StyledText::new(text.clone()).with_highlights(names))
}

/// Where `names` stand in `text`, one after another.
fn places(text: &str, names: &[&str]) -> Vec<Range<usize>> {
    let mut from = 0;
    names
        .iter()
        .filter(|name| !name.is_empty())
        .filter_map(|name| {
            let start = from + text[from..].find(name)?;
            from = start + name.len();
            Some(start..from)
        })
        .collect()
}

/// What goes where: two names with their icons and an arrow between them.
pub fn pair(
    from: (IconName, impl Into<SharedString>),
    to: (IconName, impl Into<SharedString>),
    ui: UiColors,
) -> Div {
    let glyph = |name| icon(name, ui.text_muted).size(px(14.)).flex_none();
    let name = |text: SharedString| {
        div()
            .min_w_0()
            .truncate()
            .font_weight(FontWeight::MEDIUM)
            .child(text)
    };
    div()
        .w_full()
        .flex()
        .items_center()
        .gap_2()
        .px(px(11.))
        .py(px(9.))
        .rounded(px(ui::RADIUS_SM))
        .bg(ui.hover)
        .child(glyph(from.0))
        .child(name(from.1.into()))
        .child(glyph(IconName::ArrowRight))
        .child(glyph(to.0))
        .child(name(to.1.into()))
}

/// A field under its label (none when it is empty: the title says it), with what is wrong with its text below. The dialog
/// grows to the message.
pub fn field(
    label: impl Into<SharedString>,
    input: impl IntoElement,
    error: Option<SharedString>,
    ui: UiColors,
) -> Div {
    let label = label.into();
    div()
        .w_full()
        .flex()
        .flex_col()
        .when(!label.is_empty(), |field| {
            field.child(
                div()
                    .pb(px(6.))
                    .text_size(px(SMALL))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ui.text_soft)
                    .child(label),
            )
        })
        .child(input)
        .child(motion::glide_height(
            "field-error",
            div().children(error.map(|error| {
                motion::Appear::fade().apply(
                    error.clone(),
                    div()
                        .pt(px(5.))
                        .text_size(px(SMALL))
                        .line_height(px(17.))
                        .text_color(ui.error)
                        .child(error),
                )
            })),
        ))
}

/// A short list in a frame, its rows ([`list_row`]) apart by lines.
pub fn list(
    id: impl Into<ElementId>,
    rows: impl IntoIterator<Item = AnyElement>,
    ui: UiColors,
) -> Stateful<Div> {
    let rows = rows.into_iter().enumerate().map(|(at, row)| {
        div()
            .w_full()
            .when(at > 0, |line| line.border_t_1().border_color(ui.divider))
            .child(row)
    });
    div()
        .id(id)
        .w_full()
        .max_h(px(LIST_HEIGHT))
        .overflow_y_scroll()
        .rounded(px(ui::RADIUS_SM))
        .border_1()
        .border_color(ui.divider)
        .children(rows)
}

/// A row of a [`list`].
pub fn list_row() -> Div {
    div()
        .w_full()
        .h(px(LIST_ROW))
        .px(px(11.))
        .flex()
        .items_center()
        .gap_2()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_size(px(SMALL))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_found_in_their_order() {
        let text = "Ветка main поверх main-2";
        let at = |name: &str, from: usize| {
            let start = from + text[from..].find(name).unwrap();
            start..start + name.len()
        };
        let first = at("main", 0);
        let second = at("main-2", first.end);
        assert_eq!(places(text, &["main", "main-2"]), vec![first, second]);
        assert!(places(text, &["", "нет"]).is_empty());
    }
}
