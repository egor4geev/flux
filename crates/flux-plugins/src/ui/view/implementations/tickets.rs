//! The tickets of a board (a tree of cards with `look::wrapped`, API 0.12): as tall as their texts —
//! the key and who has the task, its name, then the dates and the counts; the row's button shows
//! under the pointer and on the selected one.

use flux_plugin::api::ui::TreeRow;
use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, Div, Window, div, px};

use crate::base::components as ui;
use crate::base::icons::plugin_icon;
use crate::base::theme::{Theme, UiColors};
use crate::model::view::{ROW_ACTION_HEIGHT, single_line};
use crate::ui::view::{
    PluginView, ROW_GROUP, RowMotion, TEXT_SIZE, quiet, selection_colors, small, styled, tag_color,
};

/// The insets of a ticket's text, and of the tickets from their column's edges.
const PADDING: f32 = 10.;

const SIDE: f32 = 7.;

const GAP: f32 = 7.;

/// Who has the task, at the right of its key.
const AVATAR: f32 = 20.;

/// A task's name: a line of it, and how many of them a ticket shows.
const LINE: f32 = 18.;

const NAME_LINES: usize = 4;

impl PluginView {
    #[allow(clippy::too_many_arguments)]
    pub(in crate::ui::view) fn render_ticket(
        &self,
        tree_id: &str,
        index: usize,
        row: &TreeRow,
        selected: bool,
        focused: bool,
        motion: RowMotion,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let ticket = div()
            .id("plugin-tree-card")
            .relative()
            .w_full()
            .overflow_hidden()
            .flex()
            .flex_col()
            .px(px(PADDING))
            .pt(px(8.))
            .pb(px(7.))
            .rounded(px(ui::RADIUS_MD))
            .border_1()
            .text_size(px(TEXT_SIZE))
            .child(self.ticket_head(row, ui, window, cx))
            .children(row.subtitle.as_ref().map(|name| {
                div()
                    .mt(px(4.))
                    .mb(px(5.))
                    .w_full()
                    .line_height(px(LINE))
                    .line_clamp(NAME_LINES)
                    .text_ellipsis()
                    .text_color(ui.foreground)
                    .child(styled(name, ui, selected, false))
            }))
            .child(self.ticket_foot(tree_id, row, selected, ui, cx));
        let ticket = match selected {
            true => selection_colors(ticket, &row.key, focused, true, ui).into_any_element(),
            false => {
                let hover = UiColors::tint(ui.foreground, 0.24);
                ticket
                    .bg(ui.editor)
                    .border_color(ui.island_border)
                    .group_hover(ROW_GROUP, move |style| style.border_color(hover))
                    .into_any_element()
            }
        };
        let tree = tree_id.to_string();
        let element = div()
            .on_children_prepainted(self.record_row(tree_id, &row.key))
            .id(("plugin-tree-row", index))
            .group(ROW_GROUP)
            .w_full()
            .px(px(SIDE))
            .pb(px(GAP))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.click_row(&tree, index, event.click_count(), window, cx)
            }))
            .child(ticket);
        motion.style(element).into_any_element()
    }

    /// The key, small icons, who has the task.
    fn ticket_head(
        &self,
        row: &TreeRow,
        ui: UiColors,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let avatar = row.avatar.as_ref().map(|avatar| {
            crate::conversation::render_avatar(
                avatar,
                AVATAR,
                &self.plugin,
                cx.entity_id(),
                window,
                cx,
            )
        });
        div()
            .w_full()
            .h(px(AVATAR))
            .flex()
            .items_center()
            .gap(px(6.))
            .whitespace_nowrap()
            .children(self.ticket_icon(row.icon.as_deref(), ui))
            .child(
                small(ui.text_muted)
                    .min_w_0()
                    .flex_shrink()
                    .truncate()
                    .child(styled(&quiet(row), ui, false, true)),
            )
            .child(div().flex_1())
            .children(
                row.badge
                    .as_deref()
                    .map(|badge| small(ui.text_muted).child(single_line(badge))),
            )
            .children(avatar)
    }

    /// The tags as quiet texts of their tones, the detail after its icons; the row's button.
    fn ticket_foot(
        &self,
        tree_id: &str,
        row: &TreeRow,
        selected: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let icons = row
            .label_icons
            .iter()
            .filter_map(|name| self.ticket_icon(Some(name), ui));
        let detail = row
            .detail
            .as_deref()
            .map(|detail| small(ui.text_muted).child(single_line(detail)));
        div()
            .relative()
            .w_full()
            .min_h(px(ROW_ACTION_HEIGHT))
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(px(8.))
            .children(
                row.tags
                    .iter()
                    .map(|tag| small(tag_color(tag, ui)).child(single_line(&tag.text))),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .children(icons)
                    .children(detail),
            )
            .when(!row.actions.is_empty(), |foot| {
                foot.child(
                    div()
                        .id("plugin-row-actions")
                        .absolute()
                        .right_0()
                        .bottom_0()
                        // Over the words of a narrow ticket.
                        .rounded(px(ui::RADIUS_SM))
                        .bg(ui.editor)
                        .when(!selected, |over| {
                            over.opacity(0.)
                                .group_hover(ROW_GROUP, |style| style.opacity(1.))
                        })
                        .child(self.render_row_actions(tree_id, row, ui, cx)),
                )
            })
    }

    fn ticket_icon(&self, name: Option<&str>, ui: UiColors) -> Option<Div> {
        let icon = plugin_icon(&self.plugin, name?, &ui)?;
        Some(icon.render(ui.text_muted).size(px(12.)).flex_none())
    }
}
