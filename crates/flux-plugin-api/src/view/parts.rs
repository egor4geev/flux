//! The parts Flux's own windows are made of (API 0.12): a plugin's window built from them looks as
//! the rest of the app and follows its themes.
//!
//! ```ignore
//! row("root", [
//!     pane("sections", 158, [navigation("pages", [
//!         button("connection", &tr("Connection")).primary(),
//!         button("log", &tr("Log")),
//!     ])]),
//!     page("page", 700, [
//!         title("title", &tr("Connection")),
//!         group("bot", [
//!             setting("reply", [label("reply-label", &tr("Reply at night")), switch("on", "", true)]),
//!         ]),
//!     ]),
//! ])
//! ```

use super::{Button, Element, column, label, multiline_field, row, span, text, text_field};
use crate::host::ui::{Look, Tone};
use crate::view::SpanStyle;

/// A side of the window — its sections, a list to choose from — `width` points wide, on the quieter
/// surface.
pub fn pane(id: &str, width: u32, children: impl IntoIterator<Item = Element>) -> Element {
    column(id, children).look(Look::Pane).width(width)
}

/// A page to read or to set something up: scrolls, `width` points at most, in the middle.
pub fn page(id: &str, width: u32, children: impl IntoIterator<Item = Element>) -> Element {
    column(id, children).look(Look::Page).width(width)
}

/// A strip under the header: a search, filters, a page's buttons.
pub fn bar(id: &str, children: impl IntoIterator<Item = Element>) -> Element {
    row(id, children).look(Look::Bar)
}

/// A strip at the bottom of the window: a state and its buttons.
pub fn footer(id: &str, children: impl IntoIterator<Item = Element>) -> Element {
    row(id, children).look(Look::Footer)
}

/// A frame around the children with lines between them: [`setting`]s, facts. With the icon `warning`
/// or `error` it is a notice: what is wrong, a button at the right.
pub fn group(id: &str, children: impl IntoIterator<Item = Element>) -> Element {
    column(id, children).look(Look::Group)
}

/// A line of a [`group`]: the first child takes the room, the others stay on the right.
pub fn setting(id: &str, children: impl IntoIterator<Item = Element>) -> Element {
    row(id, children).look(Look::Setting)
}

/// A framed block; a click on it comes as `clicked`.
pub fn card(id: &str, children: impl IntoIterator<Item = Element>) -> Element {
    column(id, children).look(Look::Card)
}

/// One of several cards to choose from; a click on it comes as `clicked`.
pub fn choice_card(id: &str, chosen: bool, children: impl IntoIterator<Item = Element>) -> Element {
    column(id, children).look(if chosen { Look::ChosenCard } else { Look::Card })
}

/// One choice out of a few: the `primary` button is the made one.
pub fn segments(id: &str, buttons: impl IntoIterator<Item = Button>) -> Element {
    row(id, buttons.into_iter().map(Element::from)).look(Look::Segments)
}

/// Small filters: the `primary` buttons are on.
pub fn chips(id: &str, buttons: impl IntoIterator<Item = Button>) -> Element {
    row(id, buttons.into_iter().map(Element::from)).look(Look::Chips)
}

/// The window's sections: the `primary` button is the open one.
pub fn navigation(id: &str, buttons: impl IntoIterator<Item = Button>) -> Element {
    column(id, buttons.into_iter().map(Element::from)).look(Look::Navigation)
}

/// Children in the middle of their room, `width` points at most: nothing here yet, a step of a
/// setup. [`Element::icon`] puts an icon over them.
pub fn middle(id: &str, width: u32, children: impl IntoIterator<Item = Element>) -> Element {
    column(id, children).look(Look::Middle).width(width)
}

/// [`middle`] over Flux's landscape: a first step, a locked window.
pub fn landscape(id: &str, width: u32, children: impl IntoIterator<Item = Element>) -> Element {
    column(id, children).look(Look::Landscape).width(width)
}

/// A search field: its changes come as `changed`; ↓ goes to the list, ↵ opens the row chosen in it
/// (`activated`) or comes as `submitted`; × and Esc clear it.
pub fn search_field(id: &str, value: &str, placeholder: &str) -> Element {
    text_field(id, value, Some(placeholder)).look(Look::Search)
}

/// A page's title to edit: large, without a frame.
pub fn name_field(id: &str, value: &str, placeholder: &str) -> Element {
    text_field(id, value, Some(placeholder)).look(Look::Name)
}

/// A page's text to edit: without a frame, as tall as the room it has.
pub fn paper(id: &str, value: &str, placeholder: &str) -> Element {
    multiline_field(id, value, Some(placeholder)).look(Look::Paper)
}

/// A page's title.
pub fn title(id: &str, value: &str) -> Element {
    label(id, value).look(Look::Title)
}

/// The title of a [`group`].
pub fn heading(id: &str, value: &str) -> Element {
    label(id, value).look(Look::Heading)
}

/// An explanation: small and muted.
pub fn note(id: &str, value: &str) -> Element {
    label(id, value).look(Look::Note)
}

/// A state: a dot of the tone before the text.
pub fn status(id: &str, value: &str, tone: Tone) -> Element {
    text(id, [span(value).tone(tone)]).look(Look::Status)
}
