//! A tree's rows of two lines (API 0.5): a list of chats, the accounts of a Settings block.

use flux_plugin::api::ui::{Span, Tone, TreeRow};
use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, Div, FontWeight, Window, div, px};

use crate::base::components as ui;
use crate::base::icons::plugin_icon;
use crate::base::theme::{self, UiColors};
use crate::model::view::{TWO_LINE_HEIGHT, single_line};
use crate::ui::view::{
    Chrome, PluginView, ROW_GROUP, RowMotion, SETTINGS_ROW_GAP, bold, mention_mark,
    selection_colors, styled, tag_badge,
};

const AVATAR: f32 = 36.;

const RADIUS: f32 = 10.;

const PADDING: f32 = 9.;

/// The "@" of a chat where the user is mentioned: as tall as the unread count beside it.
const MENTION_SIZE: f32 = 18.;

/// The text of a row fades out under its buttons over this width.
const ACTIONS_FADE: f32 = 24.;

impl PluginView {
    /// The avatar (or the icon) on the left; the label, its icons and the detail (a time) on the
    /// first line; the subtitle (the last message) and the badge on the second — the accent one for
    /// unread, the muted one for a muted chat.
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
        // A Settings block's row is a card (an account) with its buttons always there; elsewhere
        // the buttons show at the row's end while it is selected or hovered, as a list row's.
        let card = self.chrome == Chrome::Settings;
        // What a row is there for (Add) is always in sight.
        let shown = card || row.actions.iter().any(|action| action.primary);
        let body = div()
            .id("plugin-tree-body")
            .size_full()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(PADDING))
            .rounded(px(RADIUS))
            .children(self.render_row_picture(tree_id, row, window, ui, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(self.render_first_line(tree_id, row, selected, ui, cx))
                    .children(render_second_line(row, selected, ui)),
            )
            .children(done_mark(row, ui))
            .when(card, |body| {
                body.px(px(12.))
                    .rounded(px(ui::RADIUS_MD))
                    .border_1()
                    .border_color(ui.island_border)
            })
            .when(!row.actions.is_empty(), |body| match shown {
                true => body.child(self.render_row_actions(tree_id, row, ui, cx)),
                false if in_times_place(row) => body,
                false => body
                    .relative()
                    .child(self.render_hidden_actions(tree_id, row, selected, focused, ui, cx)),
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

    /// The avatar or the icon; none when no row of the list has one: the texts start at its edge.
    fn render_row_picture(
        &self,
        tree_id: &str,
        row: &TreeRow,
        window: &mut Window,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        if !self.trees.get(tree_id).is_none_or(|tree| tree.has_pictures) {
            return None;
        }
        if let Some(avatar) = &row.avatar {
            let owner = cx.entity_id();
            let picture =
                crate::conversation::render_avatar(avatar, AVATAR, &self.plugin, owner, window, cx);
            return Some(picture);
        }
        let icon = row.icon.as_deref();
        let glyph = icon.and_then(|name| plugin_icon(&self.plugin, name, &ui));
        Some(
            div()
                .flex_none()
                .size(px(AVATAR))
                .flex()
                .items_center()
                .justify_center()
                .children(glyph.map(|glyph| glyph.render(ui.text_muted))),
        )
    }

    /// The name, its marks and roles, the time.
    fn render_first_line(
        &self,
        tree_id: &str,
        row: &TreeRow,
        selected: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let detail = row.detail.as_deref().map(|detail| {
            let time = div()
                .flex_none()
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.text_muted)
                .child(single_line(detail));
            match in_times_place(row) {
                true => self.render_time_or_action(tree_id, row, time, ui, cx),
                false => time,
            }
        });
        let marks = row.label_icons.iter().filter_map(|name| {
            let glyph = plugin_icon(&self.plugin, name, &ui)?;
            let color = match crate::base::agent_registry::descriptor(name, cx) {
                Some(agent) => crate::base::icons::agent_brand_color(&agent, ui),
                None if name == "claude" => ui.claude,
                None if name == "agents" => ui.text_muted,
                None => ui.dim,
            };
            Some(glyph.render(color).size(px(12.)).flex_none())
        });
        let label = div()
            .min_w_0()
            .truncate()
            .child(styled(&bold(&row.label), ui, selected, true));
        let tags = row.tags.iter().map(|tag| tag_badge(tag, ui).flex_none());
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(label)
            .children(marks)
            .children(tags)
            .child(div().flex_1())
            .children(detail)
    }

    /// The time; in a hovered row its button instead.
    fn render_time_or_action(
        &self,
        tree_id: &str,
        row: &TreeRow,
        time: Div,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex_none()
            .relative()
            .child(time.group_hover(ROW_GROUP, |style| style.opacity(0.)))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right_0()
                    .flex()
                    .items_center()
                    .opacity(0.)
                    .group_hover(ROW_GROUP, |style| style.opacity(1.))
                    .child(self.render_row_actions(tree_id, row, ui, cx)),
            )
    }

    /// The buttons over the row's end on the row's own color, the text fading under them: they take
    /// no room from its title.
    fn render_hidden_actions(
        &self,
        tree_id: &str,
        row: &TreeRow,
        selected: bool,
        focused: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let tint = match (selected, focused) {
            (true, true) => ui.list_selected,
            (true, false) => ui.list_selected_inactive,
            (false, _) => ui.hover,
        };
        let color = ui.island.blend(tint);
        let fade = gpui::linear_gradient(
            90.,
            gpui::linear_color_stop(UiColors::tint(color, 0.), 0.),
            gpui::linear_color_stop(color, 1.),
        );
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
            .child(div().w(px(ACTIONS_FADE)).h_full().bg(fade))
            .child(
                div()
                    .h_full()
                    .pr(px(PADDING))
                    .flex()
                    .items_center()
                    .rounded_r(px(RADIUS))
                    .bg(color)
                    .child(self.render_row_actions(tree_id, row, ui, cx)),
            )
    }
}

/// A row's only button shows where its time is: nothing has to lie over the row's texts.
fn in_times_place(row: &TreeRow) -> bool {
    row.detail.is_some() && matches!(row.actions.as_slice(), [action] if !action.primary)
}

/// The last message, the mention and the unread count.
fn render_second_line(row: &TreeRow, selected: bool, ui: UiColors) -> Option<Div> {
    let badge = row.badge.as_deref().filter(|_| !is_done(row));
    if row.subtitle.is_none() && badge.is_none() && !row.mention {
        return None;
    }
    // Muted, whatever stands out in it (a draft) in its own tone.
    let subtitle = row.subtitle.as_ref().map(|subtitle| {
        let quiet = subtitle.iter().map(|span| Span {
            tone: match span.tone {
                Tone::Normal => Tone::Muted,
                tone => tone,
            },
            ..span.clone()
        });
        styled(&quiet.collect::<Vec<_>>(), ui, selected, true)
    });
    let line = div()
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
                .children(subtitle),
        )
        // A mention as the messengers mark it: "@" next to the unread count.
        .when(row.mention, |line| {
            line.child(mention_mark(MENTION_SIZE, ui))
        })
        .children(badge.map(|badge| pill(row, badge, ui)));
    Some(line)
}

/// In [`Tone::Success`] the badge is a word: what is done with the row (Added).
fn is_done(row: &TreeRow) -> bool {
    row.badge_tone == Some(Tone::Success)
}

fn done_mark(row: &TreeRow, ui: UiColors) -> Option<Div> {
    let word = row.badge.as_deref().filter(|_| is_done(row))?;
    Some(
        div()
            .flex_none()
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.success)
            .child(single_line(word)),
    )
}

/// The unread count.
fn pill(row: &TreeRow, badge: &str, ui: UiColors) -> Div {
    let label = single_line(badge);
    let (background, color) = match row.badge_tone {
        Some(Tone::Accent) => (ui.accent, ui.on_accent),
        Some(Tone::Muted) => (UiColors::tint(ui.foreground, 0.12), ui.text_muted),
        _ => (UiColors::tint(ui.text_muted, 0.16), ui.text_muted),
    };
    div()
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
        .text_color(color)
        .child(label)
}
