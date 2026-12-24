//! What the installed plugins and the catalog are both drawn with: the list and the card beside it.

use gpui::prelude::*;
use gpui::{AnyElement, App, Div, FontWeight, Hsla, SharedString, Stateful, Window, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, UiColors};
use crate::i18n::tr;

/// The list; narrower in a window that has little room for the card.
const LIST_WIDTH: f32 = 306.;

const TIGHT_LIST_WIDTH: f32 = 240.;

const TIGHT: f32 = 1000.;

/// A window narrower than this shows either the list or the card.
const NARROW: f32 = 760.;

/// The tiles of the icons, in the list and in the card.
pub(crate) const FACE: f32 = 32.;

pub(crate) const BIG_FACE: f32 = 42.;

/// The small texts of the page.
const SMALL: f32 = 11.5;

/// Either the list or the card has room, not both.
pub(crate) fn narrow(window: &Window) -> bool {
    window.viewport_size().width < px(NARROW)
}

/// The list with the card beside it, or — `opened`, in a narrow window — the card in its place.
pub(crate) fn work(
    list: impl FnOnce(Div) -> Div,
    card: impl FnOnce(Div) -> Div,
    opened: bool,
    window: &Window,
    ui: UiColors,
) -> Div {
    let narrow = narrow(window);
    let width = if window.viewport_size().width < px(TIGHT) {
        TIGHT_LIST_WIDTH
    } else {
        LIST_WIDTH
    };
    let list = (!narrow || !opened).then(|| {
        // The content lies in a layer of its own: in a plain column its rows shrank to their texts.
        div()
            .relative()
            .h_full()
            .bg(ui.island.opacity(0.6))
            .map(|place| {
                if narrow {
                    place.flex_1().min_w_0()
                } else {
                    place
                        .flex_none()
                        .w(px(width))
                        .border_r_1()
                        .border_color(ui.divider)
                }
            })
            .child(list(div().absolute().inset_0().flex().flex_col()))
    });
    let card = (!narrow || opened).then(|| {
        card(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .flex_col()
                .px(px(if narrow { 16. } else { 22. }))
                .pt(px(20.)),
        )
    });
    div()
        .flex_1()
        .min_h_0()
        .w_full()
        .flex()
        .border_t_1()
        .border_color(ui.divider)
        .children(list)
        .children(card)
}

/// The way from the card back to the list, in a narrow window.
pub(crate) fn way_back(
    window: &Window,
    ui: UiColors,
    back: impl Fn(&mut Window, &mut App) + 'static,
) -> Option<Div> {
    narrow(window).then(|| {
        let link = div()
            .id("plugins-back")
            .flex_none()
            .ml(px(-5.))
            .pl(px(3.))
            .pr(px(7.))
            .py(px(3.))
            .flex()
            .items_center()
            .gap(px(3.))
            .rounded(px(ui::RADIUS_SM))
            .cursor_pointer()
            .text_size(px(12.))
            .text_color(ui.text_muted)
            .hover(move |link| link.bg(ui.hover).text_color(ui.foreground))
            .on_click(move |_, window, cx| back(window, cx))
            .child(icon(IconName::ChevronLeft, ui.text_muted).size(px(13.)))
            .child(tr("All Plugins"));
        div().flex_none().mt(px(-8.)).mb(px(8.)).flex().child(link)
    })
}

/// An icon on its tile.
pub(crate) fn face(glyph: AnyElement, size: f32, ui: UiColors) -> Div {
    div()
        .flex_none()
        .size(px(size))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(size / 4.))
        .overflow_hidden()
        .bg(ui.hover)
        .border_1()
        .border_color(ui.island_border)
        .child(glyph)
}

/// A plugin of the list; the caller adds what a click does.
pub(crate) fn row(
    id: impl Into<SharedString>,
    selected: bool,
    face: Div,
    name: impl Into<SharedString>,
    under: impl IntoElement,
    side: Option<AnyElement>,
    ui: UiColors,
) -> Stateful<Div> {
    div()
        .id(id.into())
        .w_full()
        .min_h(px(48.))
        .px(px(8.))
        .py(px(7.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(ui::RADIUS_SM))
        .cursor_pointer()
        .when(selected, |row| row.bg(ui.list_selected))
        .when(!selected, |row| row.hover(move |style| style.bg(ui.hover)))
        .child(face)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(div().truncate().child(name.into()))
                .child(
                    div()
                        .mt(px(2.))
                        .truncate()
                        .text_size(px(SMALL))
                        .text_color(ui.text_muted)
                        .child(under),
                ),
        )
        .children(side)
}

/// A state in a word, its dot before it.
pub(crate) fn state(text: impl Into<SharedString>, dot: Option<Hsla>, color: Hsla) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .min_w_0()
        .text_color(color)
        .children(dot.map(|dot| div().flex_none().size(px(6.)).rounded(px(3.)).bg(dot)))
        .child(div().min_w_0().truncate().child(text.into()))
}

/// Who the card is about: the icon, the name, and what is known of it in a line.
pub(crate) fn head(
    face: Div,
    name: impl Into<SharedString>,
    facts: Vec<AnyElement>,
    ui: UiColors,
) -> Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(13.))
        .child(face)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .truncate()
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(name.into()),
                )
                .child(
                    div()
                        .mt(px(2.))
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_x(px(14.))
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.text_muted)
                        .children(facts),
                ),
        )
}

/// The version, the authors and the way to the repository, for [`head`].
pub(crate) fn origin(
    version: &str,
    authors: &[String],
    repository: Option<&str>,
    ui: UiColors,
) -> Vec<AnyElement> {
    let mut facts = vec![div().child(version.to_string()).into_any_element()];
    if !authors.is_empty() {
        facts.push(
            div()
                .min_w_0()
                .truncate()
                .child(authors.join(", "))
                .into_any_element(),
        );
    }
    if let Some(address) = repository.map(str::to_string) {
        let shown = crate::model::catalog::repository_label(&address);
        facts.push(
            crate::base::params::link("plugin-repository", tr("Repository"), ui)
                .tooltip(ui::tooltip(shown, None))
                .on_click(move |_, _, cx| cx.open_url(&address))
                .into_any_element(),
        );
    }
    facts
}

/// The tabs of the card, the active one underlined.
pub(crate) fn tabs(
    labels: impl IntoIterator<Item = (&'static str, bool)>,
    ui: UiColors,
    choose: impl Fn(usize, &mut Window, &mut App) + Clone + 'static,
) -> Div {
    let tabs = labels
        .into_iter()
        .enumerate()
        .map(|(index, (label, active))| {
            let choose = choose.clone();
            div()
                .id(("plugin-tab", index))
                .relative()
                .pb(px(8.))
                .cursor_pointer()
                .whitespace_nowrap()
                .when(active, |tab| {
                    tab.font_weight(FontWeight::MEDIUM).child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom(px(-1.))
                            .h(px(2.))
                            .bg(ui.accent),
                    )
                })
                .when(!active, |tab| {
                    tab.text_color(ui.text_muted)
                        .hover(move |style| style.text_color(ui.foreground))
                })
                .child(label)
                .on_click(move |_, window, cx| choose(index, window, cx))
        });
    div()
        .flex_none()
        .mt(px(17.))
        .flex()
        .gap(px(18.))
        .border_b_1()
        .border_color(ui.divider)
        .children(tabs)
}

/// The body of a tab, which scrolls; `key` — another plugin's or another tab's begins at its top.
pub(crate) fn tab_body(key: String, body: impl IntoElement) -> Stateful<Div> {
    div()
        .id(SharedString::from(key))
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .pt(px(16.))
        .pb(px(24.))
        .child(body)
}

/// The rows of a list, which scroll.
pub(crate) fn rows(id: &'static str, rows: Vec<AnyElement>) -> AnyElement {
    div()
        .id(id)
        .w_full()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .px(px(8.))
        .pb(px(10.))
        .flex()
        .flex_col()
        .children(
            rows.into_iter()
                .map(|row| div().w_full().flex_none().child(row)),
        )
        .into_any_element()
}

/// The name of a group of the list.
pub(crate) fn group(label: &'static str, ui: UiColors) -> AnyElement {
    div()
        .px(px(8.))
        .pt(px(11.))
        .pb(px(5.))
        .text_size(px(SMALL))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(ui.text_muted)
        .child(label)
        .into_any_element()
}

/// Nothing to list or to show: why, and what to do.
pub(crate) fn empty(
    glyph: IconName,
    title: impl Into<SharedString>,
    hint: impl Into<SharedString>,
    way_out: Option<AnyElement>,
    ui: UiColors,
) -> AnyElement {
    let hint = hint.into();
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .px_4()
        .text_center()
        .child(icon(glyph, ui.dim).size(px(24.)))
        .child(div().text_color(ui.text_muted).child(title.into()))
        .when(!hint.is_empty(), |column| {
            column.child(
                div()
                    .max_w(px(420.))
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(hint),
            )
        })
        .children(way_out)
        .into_any_element()
}
