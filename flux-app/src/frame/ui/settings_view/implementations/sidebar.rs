//! The sidebar: the pages by groups, the plugins' pages under Plugins, the gliding selection.

use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Div, SharedString, Stateful, div, px, svg};

use crate::base::components as ui;
use crate::base::icons::{self, icon};
use crate::base::motion::{self, TransitionExt};
use crate::base::theme::{Theme, UiColors};
use crate::frame::model::settings_view::{Group, Section, sidebar_row};
use crate::frame::ui::settings_view::{Page, PageIcon, SettingsView};

const SIDEBAR_WIDTH: f32 = 200.;

/// The sidebar's rows: their height, the gap between them and the sidebar's padding — the selection
/// glides to the place they make. The rows never shrink: when they don't fit, the sidebar scrolls.
const SIDEBAR_ROW_HEIGHT: f32 = 30.;

const SIDEBAR_ROW_GAP: f32 = 2.;

const SIDEBAR_PADDING: f32 = 8.;

impl SettingsView {
    /// The open page's row among the sidebar's.
    pub(super) fn sidebar_row(&self, cx: &App) -> Option<usize> {
        let pages: Vec<(Group, Section)> = self
            .pages(cx)
            .into_iter()
            .map(|page| (page.group, page.section))
            .collect();
        sidebar_row(&self.section, &pages)
    }

    /// The pages on the left by groups; the open one is highlighted.
    pub(super) fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let mut rows: Vec<AnyElement> = Vec::new();
        let mut group = None;
        for page in self.pages(cx) {
            if group.replace(page.group) != Some(page.group) {
                rows.push(group_row(page.group, ui).into_any_element());
            }
            rows.push(self.page_row(page, cx).into_any_element());
        }
        // The selection's backdrop, under the rows: it glides to the row chosen (`motion::SMOOTH`).
        let highlight = self.sidebar_row(cx).map(|index| {
            let top = SIDEBAR_PADDING + index as f32 * (SIDEBAR_ROW_HEIGHT + SIDEBAR_ROW_GAP);
            div()
                .absolute()
                .left(px(SIDEBAR_PADDING))
                .right(px(SIDEBAR_PADDING))
                .h(px(SIDEBAR_ROW_HEIGHT))
                .rounded(px(ui::RADIUS_SM))
                .bg(ui.list_selected)
                .with_transition(
                    "settings-selection",
                    top,
                    motion::SMOOTH,
                    |highlight, top| highlight.top(px(top)),
                )
        });
        // The rows keep their height: squeezed into a short sidebar, they left the backdrop below
        // its row (0.6.1). They scroll instead, the backdrop with them.
        div()
            .id("settings-sidebar")
            .flex_none()
            .relative()
            .w(px(SIDEBAR_WIDTH))
            .p(px(SIDEBAR_PADDING))
            .flex()
            .flex_col()
            .gap(px(SIDEBAR_ROW_GAP))
            .overflow_y_scroll()
            .track_scroll(&self.sidebar_scroll)
            .border_r_1()
            .border_color(ui.divider)
            .children(highlight)
            .children(rows)
    }

    fn page_row(&self, page: Page, cx: &mut Context<Self>) -> Stateful<Div> {
        let ui = Theme::ui(cx);
        let section = page.section;
        let selected = section == self.section;
        let icon_color = if selected { ui.accent_text } else { ui.dim };
        let mark = match page.icon {
            PageIcon::Named(name) => icon(name, icon_color)
                .flex_none()
                .size(px(14.))
                .into_any_element(),
            PageIcon::File(path) => svg()
                .path(path)
                .flex_none()
                .size(px(14.))
                .text_color(icon_color)
                .into_any_element(),
            PageIcon::Agent(agent) => icons::agent_brand_icon(&agent, 14., ui),
        };
        div()
            .id(SharedString::from(format!(
                "settings-section-{}",
                section.key()
            )))
            .flex_none()
            .h(px(SIDEBAR_ROW_HEIGHT))
            .px_2()
            .when(page.parent.is_some(), |row| row.pl(px(24.)))
            .flex()
            .items_center()
            .gap_2()
            .rounded(px(ui::RADIUS_SM))
            .cursor_pointer()
            .text_color(if selected {
                ui.foreground
            } else {
                ui.text_muted
            })
            // The selection's backdrop is the sidebar's own, gliding from row to row.
            .when(!selected, |row| {
                row.hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
            })
            .on_click(
                cx.listener(move |this, _, window, cx| this.select(section.clone(), window, cx)),
            )
            .child(mark)
            .child(div().min_w_0().truncate().child(page.title))
    }
}

/// The name of a group, in a row as high as a page's.
fn group_row(group: Group, ui: UiColors) -> Div {
    div()
        .flex_none()
        .h(px(SIDEBAR_ROW_HEIGHT))
        .px_2()
        .flex()
        .items_end()
        .pb_1()
        .child(ui::section_label(group.label(), ui))
}
