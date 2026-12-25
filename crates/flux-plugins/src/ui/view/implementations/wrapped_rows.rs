//! Rows as tall as their texts (`look::wrapped`, API 0.12): the tasks of a list, the places of a
//! file, the tickets of a board; and the headings over them.

use flux_plugin::api::ui::{BadgeSpec, Span, Tone, TreeRow};
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, Div, ElementId, FontWeight, ListSizingBehavior, MouseButton,
    Window, div, list, px,
};

use crate::base::components as ui;
use crate::base::icons::{self, plugin_icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::model::view::{TreeState, single_line};
use crate::ui::view::{
    CHEVRON_SIZE, PluginView, ROW_GROUP, RowMotion, TEXT_SIZE, selection_colors, styled, tone_color,
};

/// The small texts of a row: a key, a date, a line number.
const SMALL: f32 = 11.5;

/// A line of a row's text, and how many of them a task's name takes.
const LINE: f32 = 18.5;

const NAME_LINES: usize = 2;

/// The rows under a file stand under its name.
const PLACE_INDENT: f32 = 27.;

impl PluginView {
    /// The rows of a tree one under another, each of its own height: a list that draws only those in
    /// sight, or, in what is as tall as its content, all of them.
    pub(in crate::ui::view) fn render_wrapped_tree(
        &self,
        index: usize,
        id: &str,
        tree: &TreeState,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.natural(index) {
            let rows: Vec<AnyElement> = (0..tree.visible.len())
                .filter_map(|at| self.render_wrapped_row(id, at, window, cx))
                .collect();
            return div()
                .w_full()
                .flex()
                .flex_col()
                .children(rows)
                .into_any_element();
        }
        let tree_id = id.to_string();
        let rows = list(
            tree.list.clone(),
            cx.processor(move |this: &mut Self, at: usize, window, cx| {
                if let Some(tree) = this.trees.get_mut(&tree_id) {
                    tree.settle();
                }
                this.render_wrapped_row(&tree_id, at, window, cx)
                    .unwrap_or_else(|| div().into_any_element())
            }),
        )
        .with_sizing_behavior(ListSizingBehavior::Auto)
        .size_full();
        div()
            .id(ElementId::Name(format!("plugin-tree-{id}").into()))
            .flex_1()
            .min_h_0()
            .w_full()
            .pb_2()
            .child(rows)
            .into_any_element()
    }

    fn render_wrapped_row(
        &self,
        tree_id: &str,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let ui = Theme::ui(cx);
        let tree = self.trees.get(tree_id)?;
        let visible = tree.visible.get(index).copied()?;
        let row = &tree.rows[visible.row];
        if tree.is_heading(visible.row) {
            return Some(heading(row, tree.children_count(visible.row), index, ui));
        }
        let selected = tree.selected.as_ref() == Some(&row.key);
        let focused =
            self.focus_handle.is_focused(window) && self.active_tree.as_deref() == Some(tree_id);
        let motion = self.row_motion(tree, index, visible, window);
        if tree.cards {
            return Some(
                self.render_ticket(tree_id, index, row, selected, focused, motion, window, cx),
            );
        }
        let content = match (visible.has_children, &row.subtitle) {
            (true, _) => self.file_row(tree_id, index, row, motion, ui, cx),
            (false, Some(name)) => self
                .item_line(row, ui)
                .child(name_lines(styled(name, ui, selected, false), ui)),
            (false, None) => self.place_row(row, visible.depth, selected, ui),
        };
        let content = content
            .id("plugin-tree-body")
            .relative()
            .w_full()
            .rounded(px(ui::RADIUS_MD - 2.))
            .when(!row.actions.is_empty(), |body| {
                let actions = self.render_row_actions(tree_id, row, ui, cx);
                body.child(
                    div()
                        .id("plugin-row-actions")
                        .absolute()
                        .top(px(4.))
                        .right(px(6.))
                        .rounded(px(ui::RADIUS_SM))
                        .bg(ui.island)
                        .when(!selected, |over| {
                            over.opacity(0.)
                                .group_hover(ROW_GROUP, |style| style.opacity(1.))
                        })
                        .child(actions),
                )
            });
        let content = if selected {
            selection_colors(content, &row.key, focused, false, ui).into_any_element()
        } else {
            content
                .group_hover(ROW_GROUP, move |style| style.bg(ui.hover))
                .into_any_element()
        };
        let tree = tree_id.to_string();
        let element = div()
            .on_children_prepainted(self.record_row(tree_id, &row.key))
            .id(("plugin-tree-row", index))
            .group(ROW_GROUP)
            .w_full()
            .px(px(self.row_inset()))
            .pb(px(1.))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.click_row(&tree, index, event.click_count(), window, cx)
            }))
            .child(content);
        Some(motion.style(element).into_any_element())
    }

    /// A row over others that has an icon: a file with its places.
    fn file_row(
        &self,
        tree_id: &str,
        index: usize,
        row: &TreeRow,
        motion: RowMotion,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let tree = tree_id.to_string();
        let glyph = row
            .icon
            .as_deref()
            .and_then(|name| plugin_icon(&self.plugin, name, &ui));
        div()
            .h(px(28.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(7.))
            .whitespace_nowrap()
            .child(
                div()
                    .id("plugin-row-chevron")
                    .flex_none()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.click_chevron(&tree, index, window, cx)
                        }),
                    )
                    .child(icons::chevron(motion.chevron, ui.text_muted).size(px(CHEVRON_SIZE))),
            )
            .children(glyph.map(|glyph| glyph.render(ui.text_muted).size(px(15.)).flex_none()))
            .child(
                div()
                    .min_w(px(48.))
                    .truncate()
                    .text_size(px(TEXT_SIZE))
                    .child(styled(&bold(&row.label), ui, false, true)),
            )
            .children(row.subtitle.as_ref().map(|path| {
                small(ui.text_muted)
                    .min_w_0()
                    .flex_shrink()
                    .truncate()
                    .child(styled(path, ui, false, true))
            }))
            .children(row.detail.as_deref().map(|detail| {
                small(ui.text_muted)
                    .min_w_0()
                    .flex_shrink()
                    .truncate()
                    .child(single_line(detail))
            }))
            .child(div().flex_1())
            .children(
                row.badge
                    .as_deref()
                    .map(|badge| small(ui.text_muted).child(single_line(badge))),
            )
    }

    /// The quiet first line of a task: its key, small icons, the dates at the right.
    fn item_line(&self, row: &TreeRow, ui: UiColors) -> Div {
        let icon = |name: &String| {
            plugin_icon(&self.plugin, name, &ui)
                .map(|glyph| glyph.render(ui.text_muted).size(px(13.)).flex_none())
        };
        div()
            .px(px(8.))
            .py(px(7.))
            .flex()
            .flex_col()
            .gap(px(3.))
            .child(
                div()
                    .w_full()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .whitespace_nowrap()
                    .children(row.icon.as_ref().and_then(icon))
                    .child(small(ui.text_muted).min_w_0().truncate().child(styled(
                        &quiet(row),
                        ui,
                        false,
                        true,
                    )))
                    .children(row.label_icons.iter().filter_map(icon))
                    .child(div().flex_1())
                    .children(
                        row.tags
                            .iter()
                            .map(|tag| small(tag_color(tag, ui)).child(single_line(&tag.text))),
                    )
                    .children(
                        row.detail
                            .as_deref()
                            .map(|detail| small(ui.text_muted).child(single_line(detail))),
                    )
                    .children(
                        row.badge
                            .as_deref()
                            .map(|badge| small(ui.text_muted).child(single_line(badge))),
                    ),
            )
    }

    /// A row of one text that goes on to the next lines beside its mark: a place in a file.
    fn place_row(&self, row: &TreeRow, depth: usize, selected: bool, ui: UiColors) -> Div {
        let mark = |tag: &BadgeSpec| {
            div()
                .flex_none()
                .text_size(px(10.5))
                .line_height(px(LINE))
                .font_family(theme::code_font())
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(tag_color(tag, ui))
                .child(single_line(&tag.text))
        };
        // Quieter than the file it is in.
        let text = match depth > 0 && !selected {
            true => UiColors {
                foreground: ui.text_soft,
                ..ui
            },
            false => ui,
        };
        div()
            .pl(px(if depth == 0 { 8. } else { PLACE_INDENT }))
            .pr(px(8.))
            .py(px(4.5))
            .flex()
            .items_start()
            .gap(px(7.))
            .children(
                row.icon
                    .as_deref()
                    .and_then(|name| plugin_icon(&self.plugin, name, &ui))
                    .map(|glyph| {
                        glyph
                            .render(ui.text_muted)
                            .size(px(14.))
                            .flex_none()
                            .mt(px(2.))
                    }),
            )
            .children(row.tags.iter().map(mark))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(TEXT_SIZE))
                    .line_height(px(LINE))
                    .child(styled(&row.label, text, selected, false)),
            )
            .children(row.detail.as_deref().map(|detail| {
                small(ui.text_muted)
                    .line_height(px(LINE))
                    .child(single_line(detail))
            }))
            .children(row.badge.as_deref().map(|badge| {
                small(ui.text_muted)
                    .line_height(px(LINE))
                    .child(single_line(badge))
            }))
    }
}

/// The heading of the rows under it: its name and their count.
pub(in crate::ui::view) fn heading(
    row: &TreeRow,
    count: usize,
    index: usize,
    ui: UiColors,
) -> AnyElement {
    let name = bold(&quiet(row));
    div()
        .w_full()
        .pt(px(if index == 0 { 4. } else { 11. }))
        .pb(px(4.))
        .px(px(14.))
        .flex()
        .gap(px(7.))
        .whitespace_nowrap()
        .text_size(px(11.))
        .line_height(px(15.))
        .text_color(ui.text_muted)
        .child(
            div()
                .min_w_0()
                .truncate()
                .child(styled(&name, ui, false, true)),
        )
        .child(
            row.badge
                .as_deref()
                .map_or_else(|| count.to_string(), single_line),
        )
        .into_any_element()
}

/// The row's label in the color of a small text, unless the plugin colored it.
pub(in crate::ui::view) fn quiet(row: &TreeRow) -> Vec<Span> {
    let mut spans = row.label.clone();
    for span in &mut spans {
        if span.tone == Tone::Normal {
            span.tone = Tone::Muted;
        }
    }
    spans
}

/// The same text, bold: a file over its places, a heading.
fn bold(spans: &[Span]) -> Vec<Span> {
    spans
        .iter()
        .cloned()
        .map(|span| Span { bold: true, ..span })
        .collect()
}

/// Up to [`NAME_LINES`] lines.
fn name_lines(name: gpui::StyledText, ui: UiColors) -> Div {
    div()
        .w_full()
        .min_w_0()
        .text_size(px(TEXT_SIZE))
        .line_height(px(LINE))
        .line_clamp(NAME_LINES)
        .text_ellipsis()
        .text_color(ui.foreground)
        .child(name)
}

pub(in crate::ui::view) fn small(color: gpui::Hsla) -> Div {
    div().flex_none().text_size(px(SMALL)).text_color(color)
}

pub(in crate::ui::view) fn tag_color(tag: &BadgeSpec, ui: UiColors) -> gpui::Hsla {
    match tag.tone {
        Tone::Normal => ui.text_muted,
        tone => tone_color(tone, ui),
    }
}
