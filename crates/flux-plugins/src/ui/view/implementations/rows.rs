use std::ops::Range;

use flux_plugin::api::events::UiEvent;
use flux_plugin::api::ui::{Tone, TreeRow, TreeSpec};

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, ClickEvent, Context, Div, ElementId, FontWeight, MouseButton,
    MouseDownEvent, Pixels, Window, div, px, relative, uniform_list,
};

use crate::base::components::{self as ui, RADIUS_SM};
use crate::base::icons::{self, IconName, plugin_icon};
use crate::base::motion;
use crate::base::theme::{self, Theme, UiColors};
use crate::model::view::{
    CARD_DETAIL_LINE, CARD_GAP, CARD_LINE_HEIGHT, CARD_PADDING_Y, CARD_SUBTITLE_LINE,
    CARD_TAGS_GAP, CARD_TAGS_LINE, ROW_ACTION_HEIGHT, ROW_HEIGHT, TAG_GAP, TWO_LINE_HEIGHT,
    TreeState, Visible, single_line,
};
use crate::ui::view::{
    CHEVRON_SIZE, CHEVRON_WIDTH, Chrome, PluginView, ROW_INSET, RowMotion, RowsLook,
    SETTINGS_ROW_GAP, TEXT_SIZE, empty_state, fitting_tags, heading, indent_guides, mention_mark,
    own_axis_only, selection_colors, styled, tag_badge, text_button_with_icon,
};

/// A row of two lines (API 0.5, a list of chats): its avatar, its height with the gap under it.
const TWO_LINE_AVATAR: f32 = 40.;

/// An avatar in place of a list row's icon.
const ROW_AVATAR: f32 = 18.;

/// The "@" of a chat where the user is mentioned (API 0.5): beside a two-line row's unread count
/// (as tall as it), and a smaller one in a list row or on a card.
const MENTION_SIZE: f32 = 18.;

const MENTION_SMALL: f32 = 15.;

/// The text of a two-line row fades out under its buttons over this width.
const ROW_ACTIONS_FADE: f32 = 24.;

const ICON_GAP: f32 = 2.;

const LABEL_GAP: f32 = 6.;

/// A row's label keeps this much while there is room: the detail gives way before it.
const LABEL_MIN_WIDTH: f32 = 48.;

/// How much faster than the label a row's detail shrinks in a narrow row.
const DETAIL_SHRINK: f32 = 1000.;

/// Row hover group: the box is highlighted when the mouse is over the row, including its insets.
pub(in crate::ui::view) const ROW_GROUP: &str = "plugin-tree-row";

const CARD_PADDING_X: f32 = 12.;

/// A list row shows this many tags, then "+N".
const LIST_TAGS: usize = 2;

const ROW_ACTION_GAP: f32 = 4.;

impl PluginView {
    pub(in crate::ui::view) fn render_tree(
        &self,
        index: usize,
        id: &str,
        spec: &TreeSpec,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let Some(tree) = self.trees.get(id) else {
            return div().into_any_element();
        };
        if tree.visible.is_empty() {
            let text = spec.empty_text.clone().unwrap_or_default();
            if spec.cards {
                // An empty board column says so where its cards would start.
                return div()
                    .w_full()
                    .flex_1()
                    .px(px(ROW_INSET + CARD_PADDING_X))
                    .pt_1()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.dim)
                    .child(text)
                    .into_any_element();
            }
            return empty_state(text, ui).into_any_element();
        }
        if tree.wrapped {
            return self.render_wrapped_tree(index, id, tree, window, cx);
        }
        let tree_id = id.to_string();
        let list = uniform_list(
            ElementId::Name(format!("plugin-tree-{id}").into()),
            tree.visible.len(),
            cx.processor(move |this, range: Range<usize>, window, cx| {
                this.render_tree_rows(&tree_id, range, window, cx)
            }),
        )
        .track_scroll(tree.scroll.clone())
        // A sideways swipe over a board's lane slides the board, not the lane down.
        .map(own_axis_only)
        .size_full();
        if self.natural(index) {
            // As tall as its rows: the dialog or the Settings page scrolls, not the tree.
            let rows = tree.visible.len() as f32 * self.tree_row_height(tree);
            return div()
                .flex_none()
                .w_full()
                .h(px(rows))
                .child(list)
                .into_any_element();
        }
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .pb_2()
            .child(list)
            .into_any_element()
    }

    pub(in crate::ui::view) fn render_tree_rows(
        &mut self,
        tree_id: &str,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let ui = Theme::ui(cx);
        let focused =
            self.focus_handle.is_focused(window) && self.active_tree.as_deref() == Some(tree_id);
        if let Some(tree) = self.trees.get_mut(tree_id) {
            tree.settle();
        }
        let Some(tree) = self.trees.get(tree_id) else {
            return Vec::new();
        };
        let look = self.rows_look(tree);
        range
            .filter_map(|index| {
                let visible = tree.visible.get(index).copied()?;
                let row = &tree.rows[visible.row];
                if tree.is_heading(visible.row) {
                    let count = tree.children_count(visible.row);
                    // As tall as the rows of the list, its text at the bottom.
                    let heading = heading(row, count, 0, ui);
                    return Some(
                        div()
                            .h(px(ROW_HEIGHT))
                            .flex()
                            .items_end()
                            .child(heading)
                            .into_any_element(),
                    );
                }
                let selected = tree.selected.as_ref() == Some(&row.key);
                let motion = self.row_motion(tree, index, visible, window);
                Some(if tree.cards {
                    self.render_tree_card(
                        tree_id, index, visible, row, selected, motion, focused, look, window, ui,
                        cx,
                    )
                } else if tree.two_line {
                    self.render_two_line_row(
                        tree_id, index, row, selected, motion, focused, window, ui, cx,
                    )
                } else {
                    self.render_tree_row(
                        tree_id, index, visible, row, selected, motion, focused, window, ui, cx,
                    )
                })
            })
            .collect()
    }

    /// What the tree's cards share.
    pub(in crate::ui::view) fn rows_look(&self, tree: &TreeState) -> RowsLook {
        // A card's line of tags has the list's width less the insets — as of the last frame;
        // before the first one every tag is drawn (and clipped).
        let list = match tree.wrapped {
            true => tree.list.viewport_bounds(),
            false => tree.scroll.0.borrow().base_handle.bounds(),
        };
        let width = f32::from(list.size.width);
        RowsLook {
            height: (!tree.wrapped).then(|| tree.row_height()),
            actions: tree.has_actions,
            tags_width: (width > 0.).then_some(width - 2. * (ROW_INSET + CARD_PADDING_X + 1.)),
        }
    }

    /// How a row moves now: its chevron turns, it unfolds with its parent or comes in with a view.
    pub(in crate::ui::view) fn row_motion(
        &self,
        tree: &TreeState,
        index: usize,
        visible: Visible,
        window: &Window,
    ) -> RowMotion {
        let key = &tree.rows[visible.row].key;
        let expanded = visible.has_children && tree.is_expanded(visible.row);
        let mut motion = RowMotion {
            chevron: tree.disclosure.chevron(key, expanded, window),
            unfold: tree.disclosure.unfold(index, window),
            slide: None,
        };
        if let Some(arrival) = tree.arrivals.get(key) {
            let value = motion::animate(arrival.since, arrival.curve(), window);
            if arrival.side == 0. {
                motion.unfold = motion.unfold.min(value);
            } else {
                motion.slide = Some((arrival.side, value));
            }
        }
        motion
    }

    /// Records where a row of a tree is drawn, as `<tree>/<row key>` (API 0.5): a picker the
    /// plugin opens for the row (from one of its buttons) stands under it.
    pub(in crate::ui::view) fn record_row(
        &self,
        tree_id: &str,
        key: &str,
    ) -> impl Fn(Vec<Bounds<Pixels>>, &mut Window, &mut App) + 'static {
        let (bounds, key) = (self.element_bounds.clone(), format!("{tree_id}/{key}"));
        move |children, _, _| {
            if let Some(row) = children.first() {
                bounds.borrow_mut().insert(key.clone(), *row);
            }
        }
    }

    /// A row's buttons (`tree-row.actions`): compact, the primary one in the accent. A press is
    /// `row-action`; it doesn't reach the row (no selection, no opening).
    pub(in crate::ui::view) fn render_row_actions(
        &self,
        tree_id: &str,
        row: &TreeRow,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(ROW_ACTION_GAP))
            .children(row.actions.iter().enumerate().map(|(position, action)| {
                let id = ElementId::Name(
                    format!("plugin-row-action-{tree_id}-{}-{position}", row.key).into(),
                );
                let action_icon = action
                    .icon
                    .as_deref()
                    .and_then(|name| plugin_icon(&self.plugin, name, &ui));
                let label = action.label.as_deref().map(single_line);
                let button = match (label, action_icon) {
                    (Some(label), action_icon) if action.primary => ui::primary_button(
                        id, label, true, ui,
                    )
                    .when_some(action_icon, |button, action_icon| {
                        button
                            .pl(px(7.))
                            .gap_1()
                            .flex_row_reverse()
                            .justify_end()
                            .child(action_icon.render(ui.accent_label()).size(px(13.)))
                    }),
                    (Some(label), Some(action_icon)) => text_button_with_icon(
                        id,
                        action_icon.render(ui.text_muted).size(px(13.)),
                        label,
                        ui,
                    ),
                    (Some(label), None) => ui::text_button(id, label, false, ui),
                    (None, Some(action_icon)) => {
                        ui::icon_button_plugin(id, &action_icon, ui).size(px(ROW_ACTION_HEIGHT))
                    }
                    (None, None) => {
                        ui::icon_button(id, IconName::More, ui).size(px(ROW_ACTION_HEIGHT))
                    }
                };
                // A labelled button is a notch smaller than a toolbar's: it sits on a card.
                let button = if action.label.is_some() {
                    button
                        .h(px(ROW_ACTION_HEIGHT))
                        .px(px(8.))
                        .text_size(px(theme::TEXT_SM))
                } else {
                    button
                };
                let button = match action.tooltip.as_deref() {
                    Some(tooltip) => button.tooltip(ui::tooltip(single_line(tooltip), None)),
                    None => button,
                };
                let tree = tree_id.to_string();
                let key = row.key.clone();
                let action = action.id.clone();
                button
                    // The press is the button's: the row under it neither selects nor opens.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.emit(&tree, UiEvent::RowAction((key.clone(), action.clone())), cx);
                    }))
            }))
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::ui::view) fn render_tree_row(
        &self,
        tree_id: &str,
        index: usize,
        visible: Visible,
        row: &TreeRow,
        selected: bool,
        motion: RowMotion,
        focused: bool,
        window: &mut Window,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let row_icon = row
            .icon
            .as_deref()
            .and_then(|name| plugin_icon(&self.plugin, name, &ui));
        let avatar = row.avatar.as_ref().map(|avatar| {
            crate::conversation::render_avatar(
                avatar,
                ROW_AVATAR,
                &self.plugin,
                cx.entity_id(),
                window,
                cx,
            )
        });
        let chevron = {
            let tree = tree_id.to_string();
            div()
                .flex_none()
                .w(px(CHEVRON_WIDTH))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .when(visible.has_children, |chevron| {
                    chevron.on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            this.click_chevron(&tree, index, window, cx)
                        }),
                    )
                })
                .children(
                    visible
                        .has_children
                        .then(|| icons::chevron(motion.chevron, ui.dim).size(px(CHEVRON_SIZE))),
                )
        };
        // The id lets the hover's backdrop fade.
        let body = div()
            .id("plugin-tree-body")
            .relative()
            .size_full()
            .overflow_hidden()
            .flex()
            .items_center()
            .pr_2()
            .rounded(px(RADIUS_SM))
            .child(indent_guides(visible.depth, ui))
            .child(chevron)
            .map(|body| match avatar {
                Some(avatar) => body.child(avatar.ml(px(ICON_GAP))),
                None => body.children(
                    row_icon.map(|row_icon| row_icon.render(ui.text_muted).ml(px(ICON_GAP))),
                ),
            })
            .child(
                div()
                    .ml(px(LABEL_GAP))
                    .min_w(px(LABEL_MIN_WIDTH))
                    .flex_shrink()
                    .truncate()
                    .flex()
                    .gap(px(LABEL_GAP))
                    .child(styled(&row.label, ui, selected, true))
                    .children(
                        row.subtitle
                            .as_ref()
                            .map(|subtitle| styled(subtitle, ui, selected, true)),
                    ),
            )
            // Tags after the label, whole: the first few, then "+N"; the label truncates first.
            .when(!row.tags.is_empty(), |body| {
                let hidden = row.tags.len().saturating_sub(LIST_TAGS);
                body.child(
                    div()
                        .ml(px(LABEL_GAP))
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(TAG_GAP))
                        .children(
                            row.tags
                                .iter()
                                .take(LIST_TAGS)
                                .map(|tag| tag_badge(tag, ui)),
                        )
                        .when(hidden > 0, |tags| {
                            tags.child(ui::badge(format!("+{hidden}"), ui.text_muted))
                        }),
                )
            })
            // In a narrow row the detail gives way first (a line number keeps its width when there
            // is room), then the label; never wider than half of the row.
            .children(row.detail.clone().map(|detail| {
                let mut detail = div()
                    .ml(px(LABEL_GAP))
                    .min_w_0()
                    .max_w(relative(0.5))
                    .truncate()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(if selected { ui.text_muted } else { ui.dim })
                    .child(single_line(&detail));
                detail.style().flex_shrink = Some(DETAIL_SHRINK);
                detail
            }))
            .child(div().flex_1().min_w(px(LABEL_GAP)))
            .when(row.mention, |body| {
                body.child(mention_mark(MENTION_SMALL, ui).mr(px(4.)))
            })
            .children(row.badge.clone().map(|badge| {
                ui::badge(
                    single_line(&badge),
                    match row.badge_tone {
                        Some(Tone::Accent) => ui.accent_text,
                        _ => ui.text_muted,
                    },
                )
            }))
            // The row's buttons: at its end while it is selected; while it is only hovered, over
            // its end — so they take no room from the label in the other rows. They fade in under
            // the pointer (an id keeps the fade).
            .when(!row.actions.is_empty(), |body| {
                let actions = self.render_row_actions(tree_id, row, ui, cx);
                if selected {
                    body.child(div().ml(px(LABEL_GAP)).child(actions))
                } else {
                    body.child(
                        div()
                            .id("plugin-row-actions")
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .right_0()
                            .flex()
                            .items_center()
                            .opacity(0.)
                            .group_hover(ROW_GROUP, |style| style.opacity(1.))
                            .child(
                                div()
                                    .h_full()
                                    .pl_1()
                                    .pr_1()
                                    .flex()
                                    .items_center()
                                    .rounded_r(px(RADIUS_SM))
                                    .bg(ui.island)
                                    .child(actions),
                            ),
                    )
                }
            });
        let body = if selected {
            selection_colors(body, &row.key, focused, false, ui).into_any_element()
        } else {
            body.group_hover(ROW_GROUP, move |style| style.bg(ui.hover))
                .into_any_element()
        };
        let tree = tree_id.to_string();
        let element = div()
            .on_children_prepainted(self.record_row(tree_id, &row.key))
            .id(("plugin-tree-row", index))
            .group(ROW_GROUP)
            .h(px(ROW_HEIGHT))
            .w_full()
            .px(px(ROW_INSET))
            .whitespace_nowrap()
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.click_row(&tree, index, event.click_count(), window, cx)
            }))
            .child(body);
        motion.style(element).into_any_element()
    }

    /// A row of two lines (API 0.5, a list of chats): the avatar (or the icon) on the left; the
    /// label, its icons and the detail (a time) on the first line; the subtitle (the last message)
    /// and the badge on the second — the accent one for unread, the muted one for a muted chat.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::ui::view) fn render_two_line_row(
        &self,
        tree_id: &str,
        index: usize,
        row: &TreeRow,
        selected: bool,
        motion: RowMotion,
        focused: bool,
        window: &mut Window,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // No row of the list has a picture: the texts start at its edge.
        let pictures = self.trees.get(tree_id).is_none_or(|tree| tree.has_pictures);
        let picture = pictures.then(|| match &row.avatar {
            Some(avatar) => crate::conversation::render_avatar(
                avatar,
                TWO_LINE_AVATAR,
                &self.plugin,
                cx.entity_id(),
                window,
                cx,
            ),
            None => div()
                .flex_none()
                .size(px(TWO_LINE_AVATAR))
                .flex()
                .items_center()
                .justify_center()
                .children(
                    row.icon
                        .as_deref()
                        .and_then(|name| plugin_icon(&self.plugin, name, &ui))
                        .map(|glyph| glyph.render(ui.text_muted)),
                ),
        });
        let label_icons = row.label_icons.iter().filter_map(|name| {
            plugin_icon(&self.plugin, name, &ui).map(|glyph| {
                let color = if let Some(desc) = crate::base::agent_registry::descriptor(name, cx) {
                    crate::base::icons::agent_brand_color(&desc, ui)
                } else {
                    match name.as_str() {
                        "claude" => ui.claude,
                        "agents" => ui.accent_text,
                        _ => ui.dim,
                    }
                };
                glyph.render(color).size(px(12.))
            })
        });
        let body = div()
            .id("plugin-tree-body")
            .size_full()
            .flex()
            .items_center()
            .gap(px(11.))
            .px(px(10.))
            .rounded(px(9.))
            .children(picture)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(styled(&row.label, ui, selected, true)),
                            )
                            .children(label_icons)
                            // Tags after the name (API 0.5): a member's roles.
                            .children(row.tags.iter().map(|tag| tag_badge(tag, ui).flex_none()))
                            .child(div().flex_1())
                            .children(row.detail.clone().map(|detail| {
                                div()
                                    .flex_none()
                                    .text_size(px(theme::TEXT_XS))
                                    .text_color(ui.dim)
                                    .child(single_line(&detail))
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(12.5))
                                    .text_color(ui.text_muted)
                                    .children(
                                        row.subtitle
                                            .as_ref()
                                            .map(|subtitle| styled(subtitle, ui, selected, true)),
                                    ),
                            )
                            // A mention as the messengers mark it: "@" next to the unread count.
                            .when(row.mention, |line| {
                                line.child(mention_mark(MENTION_SIZE, ui))
                            })
                            .children(unread_pill(row, ui)),
                    ),
            );
        // A Settings block's row is a card (an account) with its buttons always there; elsewhere
        // the buttons show at the row's end while it is selected or hovered, as a list row's.
        let card = self.chrome == Chrome::Settings;
        let body = body
            .when(card, |body| {
                body.px(px(12.))
                    .rounded(px(ui::RADIUS_MD))
                    .border_1()
                    .border_color(ui.island_border)
            })
            .when(!row.actions.is_empty(), |body| {
                let actions = self.render_row_actions(tree_id, row, ui, cx);
                if card {
                    return body.child(actions);
                }
                // Over the row's end on the row's own color, the text fading under them: a
                // chat's buttons take no room from its title (a list of chats has several).
                let tint = match (selected, focused) {
                    (true, true) => ui.list_selected,
                    (true, false) => ui.list_selected_inactive,
                    (false, _) => ui.hover,
                };
                let color = ui.island.blend(tint);
                body.relative().child(
                    div()
                        .id("plugin-row-actions")
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .right_0()
                        .flex()
                        .when(!selected, |overlay| {
                            overlay
                                .opacity(0.)
                                .group_hover(ROW_GROUP, |style| style.opacity(1.))
                        })
                        .child(
                            div()
                                .w(px(ROW_ACTIONS_FADE))
                                .h_full()
                                .bg(gpui::linear_gradient(
                                    90.,
                                    gpui::linear_color_stop(UiColors::tint(color, 0.), 0.),
                                    gpui::linear_color_stop(color, 1.),
                                )),
                        )
                        .child(
                            div()
                                .h_full()
                                .pr(px(10.))
                                .flex()
                                .items_center()
                                .rounded_r(px(9.))
                                .bg(color)
                                .child(actions),
                        ),
                )
            });
        let body = if selected {
            selection_colors(body, &row.key, focused, false, ui).into_any_element()
        } else {
            body.group_hover(ROW_GROUP, move |style| style.bg(ui.hover))
                .into_any_element()
        };
        let tree = tree_id.to_string();
        let gap = if card { SETTINGS_ROW_GAP } else { 2. };
        let element = div()
            .on_children_prepainted(self.record_row(tree_id, &row.key))
            .id(("plugin-tree-row", index))
            .group(ROW_GROUP)
            .h(px(TWO_LINE_HEIGHT - 2. + gap))
            .w_full()
            .px(px(self.row_inset()))
            .pb(px(gap))
            .whitespace_nowrap()
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.click_row(&tree, index, event.click_count(), window, cx)
            }))
            .child(body);
        motion.style(element).into_any_element()
    }

    /// A row of a tree of cards (a board's column): the icon, the label and the badge, the
    /// subtitle under them (two lines at most), the detail — on a card of a fixed height, with a gap
    /// under it. Selection, hover and clicks are those of a list row.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::ui::view) fn render_tree_card(
        &self,
        tree_id: &str,
        index: usize,
        visible: Visible,
        row: &TreeRow,
        selected: bool,
        motion: RowMotion,
        focused: bool,
        look: RowsLook,
        window: &mut Window,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let row_icon = row
            .icon
            .as_deref()
            .and_then(|name| plugin_icon(&self.plugin, name, &ui));
        let chevron = visible.has_children.then(|| {
            let tree = tree_id.to_string();
            div()
                .flex_none()
                .w(px(CHEVRON_WIDTH))
                .flex()
                .items_center()
                .justify_center()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        this.click_chevron(&tree, index, window, cx)
                    }),
                )
                .child(icons::chevron(motion.chevron, ui.dim).size(px(CHEVRON_SIZE)))
        });
        let first_line = div()
            .flex_none()
            .h(px(CARD_LINE_HEIGHT))
            .flex()
            .items_center()
            .gap(px(LABEL_GAP))
            .whitespace_nowrap()
            .children(chevron)
            .children(row_icon.map(|row_icon| row_icon.render(ui.text_muted)))
            .child(
                div()
                    .min_w_0()
                    .flex_shrink()
                    .truncate()
                    .child(styled(&row.label, ui, selected, true)),
            )
            .child(div().flex_1())
            .when(row.mention, |line| {
                line.child(mention_mark(MENTION_SMALL, ui).mr(px(4.)))
            })
            .children(
                row.badge
                    .clone()
                    .map(|badge| ui::badge(single_line(&badge), ui.text_muted)),
            );
        // A card as tall as its texts shows more of them.
        let lines = if look.height.is_some() { 2 } else { 4 };
        // The id lets the hover's backdrop fade.
        let card = div()
            .id("plugin-tree-card")
            .map(|card| match look.height {
                Some(_) => card.size_full(),
                None => card.w_full(),
            })
            .overflow_hidden()
            .flex()
            .flex_col()
            .px(px(CARD_PADDING_X))
            .py(px(CARD_PADDING_Y))
            .rounded(px(ui::RADIUS_MD))
            .border_1()
            .text_size(px(TEXT_SIZE))
            .child(first_line)
            .children(card_subtitle(row, lines, selected, ui))
            // One line of tags: the ones that fit, then "+N" for the rest.
            .when(!row.tags.is_empty(), |card| {
                let shown = fitting_tags(&row.tags, look.tags_width, window);
                let hidden = row.tags.len() - shown;
                card.child(
                    div()
                        .flex_none()
                        .mt(px(CARD_TAGS_GAP))
                        .h(px(CARD_TAGS_LINE))
                        .flex()
                        .items_center()
                        .gap(px(TAG_GAP))
                        .overflow_hidden()
                        .children(row.tags[..shown].iter().map(|tag| tag_badge(tag, ui)))
                        .when(hidden > 0, |line| {
                            line.child(ui::badge(format!("+{hidden}"), ui.text_muted))
                        }),
                )
            })
            .child(div().flex_1().min_h(px(6.)))
            // The foot: the detail, and the row's buttons on the right.
            .when(row.detail.is_some() || !row.actions.is_empty(), |card| {
                card.child(
                    div()
                        .flex_none()
                        .h(px(if look.actions {
                            ROW_ACTION_HEIGHT
                        } else {
                            CARD_DETAIL_LINE
                        }))
                        .flex()
                        .items_center()
                        .gap(px(LABEL_GAP))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .line_height(px(CARD_DETAIL_LINE))
                                .truncate()
                                .text_size(px(theme::TEXT_SM))
                                .text_color(if selected { ui.text_muted } else { ui.dim })
                                .children(row.detail.as_deref().map(single_line)),
                        )
                        .when(!row.actions.is_empty(), |foot| {
                            foot.child(self.render_row_actions(tree_id, row, ui, cx))
                        }),
                )
            });
        let card = if selected {
            selection_colors(card, &row.key, focused, true, ui).into_any_element()
        } else {
            card.bg(ui.elevated)
                .border_color(ui.elevated_border)
                .group_hover(ROW_GROUP, move |style| style.bg(ui.hover))
                .into_any_element()
        };
        let tree = tree_id.to_string();
        let element = div()
            .on_children_prepainted(self.record_row(tree_id, &row.key))
            .id(("plugin-tree-row", index))
            .group(ROW_GROUP)
            .when_some(look.height, |row, height| row.h(px(height)))
            .w_full()
            .px(px(ROW_INSET))
            .pb(px(CARD_GAP))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.click_row(&tree, index, event.click_count(), window, cx)
            }))
            .child(card);
        motion.style(element).into_any_element()
    }
}

/// How much is new in a chat: a pill at the end of a two-line row, on the accent while it notifies.
fn unread_pill(row: &TreeRow, ui: UiColors) -> Option<Div> {
    let (background, color) = match row.badge_tone {
        Some(Tone::Accent) => (ui.accent, ui.on_accent),
        Some(Tone::Muted) => (UiColors::tint(ui.foreground, 0.12), ui.text_muted),
        _ => (UiColors::tint(ui.text_muted, 0.16), ui.text_muted),
    };
    let pill = div()
        .flex_none()
        .min_w(px(18.))
        .h(px(18.))
        .px(px(5.))
        .rounded(px(9.))
        .bg(background)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(theme::TEXT_XS))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color);
    row.badge
        .as_deref()
        .map(|badge| pill.child(single_line(badge)))
}

/// The name of a card's task, `lines` lines at most.
fn card_subtitle(row: &TreeRow, lines: usize, selected: bool, ui: UiColors) -> Option<Div> {
    let subtitle = row.subtitle.as_ref()?;
    let name = div()
        .flex_none()
        .mt(px(4.))
        .min_w_0()
        .line_height(px(CARD_SUBTITLE_LINE))
        .line_clamp(lines)
        .text_ellipsis()
        .text_color(ui.foreground)
        .child(styled(subtitle, ui, selected, false));
    Some(name)
}
