//! The sidebar: the search field, the pages by groups, the gliding selection.

use gpui::prelude::*;
use gpui::{AnyElement, Context, Focusable as _, FontWeight, SharedString, Stateful, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::motion::{self, TransitionExt};
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::model::settings_view::{Group, NavRow, Section};
use crate::frame::ui::settings_view::{Badge, Find, Page, Remembered, SettingsView};
use crate::i18n::tr;

const WIDTH: f32 = 226.;

/// In a narrow window.
const NARROW_WIDTH: f32 = 172.;

/// The rows' heights with the gap under each: the selection glides to the place they make. The rows
/// never shrink: when they don't fit, the sidebar scrolls.
const ROW_HEIGHT: f32 = 30.;

const GROUP_HEIGHT: f32 = 33.;

/// Nothing is above the first group: it is lower.
const FIRST_GROUP_HEIGHT: f32 = 24.;

const GAP: f32 = 1.;

const PADDING: f32 = 8.;

/// The group of a heading with its arrow.
const HEADING: &str = "settings-group";

impl SettingsView {
    pub(super) fn render_sidebar(
        &mut self,
        found: Option<&[(Section, usize)]>,
        narrow: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let (elements, selection) = self.nav_elements(found, cx);
        // Once the sidebar is laid out: before its first frame the scroll doesn't know its size and
        // drops the request. The selection's backdrop is the first child.
        if self.reveal && self.nav_scroll.bounds().size.height > px(0.) {
            self.reveal = false;
            if let Some((index, _)) = selection {
                self.nav_scroll.scroll_to_item(1 + index);
            }
        }
        // The selection's backdrop, under the rows: it glides to the row chosen (`motion::SMOOTH`).
        let highlight = selection.map(|(_, top)| {
            div()
                .absolute()
                .left(px(PADDING))
                .right(px(PADDING))
                .h(px(ROW_HEIGHT))
                .rounded(px(ui::RADIUS_SM))
                .bg(ui.list_selected)
                .with_transition(
                    "settings-selection",
                    top,
                    motion::SMOOTH,
                    |highlight, top| highlight.top(px(top)),
                )
        });
        let nothing = elements.is_empty().then(|| {
            div()
                .px(px(9.))
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(tr("No such sections"))
        });
        div()
            .key_context("SettingsNav")
            .track_focus(&self.nav_focus)
            .on_action(cx.listener(Self::next_row))
            .on_action(cx.listener(Self::previous_row))
            .on_action(cx.listener(Self::open_row))
            .on_action(cx.listener(Self::fold_group))
            .on_action(cx.listener(Self::unfold_group))
            .flex_none()
            .w(px(if narrow { NARROW_WIDTH } else { WIDTH }))
            .h_full()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(ui.island)
            .rounded_bl(px(ui::RADIUS_XL - 1.))
            .border_r_1()
            .border_color(ui.divider)
            .child(self.search_field(cx))
            .child(
                div()
                    .id("settings-sidebar")
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .px(px(PADDING))
                    .pb(px(14.))
                    .flex()
                    .flex_col()
                    .gap(px(GAP))
                    .overflow_y_scroll()
                    .track_scroll(&self.nav_scroll)
                    .child(
                        div()
                            .absolute()
                            .children(highlight)
                            .left_0()
                            .right_0()
                            .top_0(),
                    )
                    .children(elements)
                    .children(nothing),
            )
    }

    /// The rows, and where the page shown is among them: its index and its top.
    fn nav_elements(
        &mut self,
        found: Option<&[(Section, usize)]>,
        cx: &mut Context<Self>,
    ) -> (Vec<AnyElement>, Option<(usize, f32)>) {
        let pages = self.pages(cx);
        let sections: Option<Vec<Section>> =
            found.map(|found| found.iter().map(|(section, _)| section.clone()).collect());
        let rows = self.nav_rows(&pages, sections.as_deref(), cx);
        let mut top = 0.;
        let mut selection = None;
        let mut elements: Vec<AnyElement> = Vec::new();
        for (index, row) in rows.iter().enumerate() {
            match row {
                NavRow::Group { group, folded } => {
                    let height = if index == 0 {
                        FIRST_GROUP_HEIGHT
                    } else {
                        GROUP_HEIGHT
                    };
                    elements.push(
                        self.group_row(*group, *folded, found.is_none(), height, cx)
                            .into_any_element(),
                    );
                    top += height + GAP;
                }
                NavRow::Page(page) => {
                    let page = &pages[*page];
                    let selected = !self.covered() && page.section == self.section;
                    if selected {
                        selection = Some((index, top));
                    }
                    // While something is looked for, the answers of the page.
                    let badge = match found {
                        Some(found) => found
                            .iter()
                            .find(|(at, _)| *at == page.section)
                            .map(|(_, count)| Badge::Count(*count)),
                        None => (page.badge)(cx),
                    };
                    elements.push(self.page_row(page, selected, badge, cx).into_any_element());
                    top += ROW_HEIGHT + GAP;
                }
            }
        }
        (elements, selection)
    }

    fn search_field(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ui = Theme::ui(cx);
        let typed = !self.search.read(cx).is_empty();
        let side = if typed {
            ui::icon_button("settings-search-clear", IconName::Close, ui)
                .size(px(20.))
                .tooltip(ui::tooltip(tr("Clear"), None))
                .on_click(cx.listener(|this, _, window, cx| this.clear_search(window, cx)))
                .into_any_element()
        } else {
            div()
                .flex_none()
                .pr_1()
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.dim)
                .children(ui::shortcut_for(&Find, cx))
                .into_any_element()
        };
        let focus = self.search.focus_handle(cx);
        let focused = self.search_focused;
        let field = div()
            .id("settings-search")
            .flex_none()
            .h(px(30.))
            .mt_3()
            .mx(px(10.))
            .mb_2()
            .pl(px(9.))
            .pr(px(5.))
            .flex()
            .items_center()
            .gap(px(7.))
            .rounded(px(ui::RADIUS_SM))
            .bg(ui.editor)
            .border_1()
            .cursor_text()
            .on_click(move |_, window, _| window.focus(&focus))
            .child(icon(IconName::Search, ui.text_muted).size(px(14.)))
            .child(div().flex_1().min_w_0().child(self.search.clone()))
            .child(side);
        ui::focus_field(field, "settings-search-focus", focused, ui)
    }

    /// The name of a group; a click folds it.
    fn group_row(
        &self,
        group: Group,
        folded: bool,
        folds: bool,
        height: f32,
        cx: &mut Context<Self>,
    ) -> Stateful<gpui::Div> {
        let ui = Theme::ui(cx);
        let arrow = if folded {
            IconName::ChevronRight
        } else {
            IconName::ChevronDown
        };
        div()
            .id(group.label())
            .group(HEADING)
            .flex_none()
            .h(px(height))
            .px(px(9.))
            .pb(px(5.))
            .flex()
            .items_end()
            .justify_between()
            .text_size(px(theme::TEXT_XS))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(ui.text_muted)
            .child(group.label())
            .when(folds, |row| {
                row.cursor_pointer()
                    .hover(move |style| style.text_color(ui.foreground))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        let folded = &mut cx.default_global::<Remembered>().folded;
                        if !folded.remove(&group) {
                            folded.insert(group);
                        }
                        cx.notify();
                    }))
                    .child(
                        div()
                            .when(!folded, |arrow| {
                                arrow
                                    .invisible()
                                    .group_hover(HEADING, |style| style.visible())
                            })
                            .child(icon(arrow, ui.text_muted).size(px(11.))),
                    )
            })
    }

    fn page_row(
        &self,
        page: &Page,
        selected: bool,
        badge: Option<Badge>,
        cx: &mut Context<Self>,
    ) -> Stateful<gpui::Div> {
        let ui = Theme::ui(cx);
        let section = page.section.clone();
        let color = if selected {
            ui.accent_text
        } else {
            ui.text_muted
        };
        div()
            .id(SharedString::from(format!(
                "settings-section-{}",
                section.key()
            )))
            .flex_none()
            .h(px(ROW_HEIGHT))
            .px(px(9.))
            .when(page.parent.is_some(), |row| row.pl(px(26.)))
            .flex()
            .items_center()
            .gap(px(9.))
            .rounded(px(ui::RADIUS_SM))
            .cursor_pointer()
            .text_size(px(13.))
            .text_color(if selected {
                ui.foreground
            } else {
                ui.text_soft
            })
            // The selection's backdrop is the sidebar's own, gliding from row to row.
            .when(!selected, |row| {
                row.hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
            })
            .on_click(
                cx.listener(move |this, _, window, cx| this.go(section.clone(), None, window, cx)),
            )
            .child(page.icon.render(15., color, ui))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(page.title.clone()),
            )
            .children(badge.map(|badge| badge_mark(badge, ui)))
    }
}

/// A quiet number, or a dot.
fn badge_mark(badge: Badge, ui: UiColors) -> impl IntoElement {
    let mark = div().flex_none();
    match badge {
        Badge::Count(count) => mark
            .text_size(px(theme::TEXT_XS))
            .text_color(ui.text_muted)
            .child(count.to_string()),
        Badge::Call => mark.mr(px(2.)).size(px(7.)).rounded_full().bg(ui.warning),
    }
}
