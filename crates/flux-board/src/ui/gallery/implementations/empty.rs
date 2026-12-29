//! Empty states, highlighted search text runs, and agent brand icon helpers.

use std::ops::Range;

use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::icons::{GEMINI_LOGO, IconName, icon};
use flux_base::theme::UiColors;
use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, Context, Div, FontWeight, Hsla, div, img, px};

use crate::model::structs::gallery_snippet::GallerySnippet;
use crate::ui::gallery::structs::board_gallery::BoardGallery;

/// Renders the gallery's empty state: either no saved boards at all, or filters returned 0 matches.
pub(in crate::ui::gallery) fn render_empty_state(
    has_any_boards: bool,
    ui: UiColors,
    cx: &mut Context<BoardGallery>,
) -> Div {
    if !has_any_boards {
        return div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(ui::empty_state(
                IconName::Gallery,
                tr("No saved boards yet"),
                tr("Save any board from a chat to find and revisit it here."),
                ui,
            ));
    }
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .child(
            ui::empty_state(
                IconName::Search,
                tr("No matching boards"),
                tr("Try removing some filters or changing your search query."),
                ui,
            )
            .child(div().pt_2().child(
                ui::primary_button("gallery-empty-reset", tr("Reset Filters"), true, ui).on_click(
                    cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.clear_filters_and_focus(window, cx);
                    }),
                ),
            )),
        )
}

/// Renders `text` with an optional matched byte range highlighted in `ui.accent_soft` / `ui.accent_text`.
pub(in crate::ui::gallery) fn render_highlighted(
    text: &str,
    range: Option<&Range<usize>>,
    base_color: Hsla,
    ui: UiColors,
    weight: FontWeight,
) -> Div {
    let Some(range) = range.filter(|r| {
        r.start < r.end
            && r.end <= text.len()
            && text.is_char_boundary(r.start)
            && text.is_char_boundary(r.end)
    }) else {
        return div()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_color(base_color)
            .font_weight(weight)
            .child(text.to_string());
    };

    let before = &text[..range.start];
    let matched = &text[range.start..range.end];
    let after = &text[range.end..];

    div()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .flex()
        .items_center()
        .text_color(base_color)
        .font_weight(weight)
        .when(!before.is_empty(), |row| row.child(before.to_string()))
        .child(
            div()
                .flex_none()
                .px(px(1.))
                .rounded(px(3.))
                .bg(ui.accent_soft)
                .text_color(ui.accent_text)
                .child(matched.to_string()),
        )
        .when(!after.is_empty(), |row| row.child(after.to_string()))
}

/// Renders a body-search snippet with leading/trailing ellipsis and highlighted match.
pub(in crate::ui::gallery) fn render_snippet(snippet: &GallerySnippet, ui: UiColors) -> Div {
    let mut full = String::with_capacity(snippet.text.len() + 6);
    let mut offset = 0usize;
    if snippet.prefix_ellipsis {
        full.push('…');
        offset = '…'.len_utf8();
    }
    full.push_str(&snippet.text);
    if snippet.suffix_ellipsis {
        full.push('…');
    }
    let range = (snippet.match_range.start + offset)..(snippet.match_range.end + offset);
    render_highlighted(&full, Some(&range), ui.text_soft, ui, FontWeight::NORMAL)
}

/// Renders a small brand mark for an agent id (`"claude"`, `"gemini"`, `"codex"` / `"chatgpt"`).
pub(crate) fn agent_mark(agent_id: &str, size: f32, ui: UiColors) -> AnyElement {
    match agent_id {
        "claude" => icon(IconName::Claude, ui.claude)
            .flex_none()
            .size(px(size))
            .into_any_element(),
        "gemini" => img(GEMINI_LOGO)
            .flex_none()
            .size(px(size))
            .into_any_element(),
        "codex" | "chatgpt" => icon(IconName::ChatGpt, ui.foreground)
            .flex_none()
            .size(px(size))
            .into_any_element(),
        _ => icon(IconName::Agent, ui.text_muted)
            .flex_none()
            .size(px(size))
            .into_any_element(),
    }
}
