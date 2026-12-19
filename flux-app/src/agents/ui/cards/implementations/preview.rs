use std::sync::Arc;

use gpui::prelude::*;
use gpui::{AnyElement, Context, SharedString, div, px};

use crate::agents::chat::ClaudeChat;
use crate::agents::model::cards::{PreviewKind, preview_lines, reason_text};
use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::markdown::{self, Block};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::trf;

/// How many lines of an edit's first block the card shows.
const PREVIEW_LINES: usize = 6;

const PLAN_MAX_HEIGHT: f32 = 280.;

/// An edit's first changed block, as in a unified diff; or why the edit doesn't apply.
pub(in crate::agents::ui::cards) fn render_edit_preview(
    proposal: &flux_agent::edits::EditProposal,
    ui: UiColors,
) -> AnyElement {
    let proposed = match &proposal.proposed {
        Ok(text) => text,
        Err(reason) => {
            return div()
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.warning)
                .child(icon(IconName::Warning, ui.warning).size(px(12.)))
                .child(trf("The edit doesn't apply: {0}", &[&reason_text(reason)]))
                .into_any_element();
        }
    };
    let original = proposal.original.as_deref().unwrap_or("");
    let lines = preview_lines(original, proposed, PREVIEW_LINES);
    let rows = lines.into_iter().map(|(kind, number, text)| {
        let (sign, color, background) = match kind {
            PreviewKind::Removed => ("−", ui.diff_deleted, ui.diff_deleted_bg),
            PreviewKind::Added => ("+", ui.diff_added, ui.diff_added_bg),
            PreviewKind::More => (" ", ui.dim, gpui::transparent_black()),
        };
        div()
            .flex()
            .gap(px(6.))
            .px(px(6.))
            .bg(background)
            .whitespace_nowrap()
            .overflow_hidden()
            .child(
                div()
                    .flex_none()
                    .w(px(28.))
                    .text_color(ui.dim)
                    .child(number.map(|n| n.to_string()).unwrap_or_default()),
            )
            .child(div().flex_none().text_color(color).child(sign))
            .child(
                div()
                    .text_color(if kind == PreviewKind::More {
                        ui.dim
                    } else {
                        ui.foreground
                    })
                    .child(text),
            )
    });
    div()
        .py(px(4.))
        .rounded(px(ui::RADIUS_SM))
        .bg(ui.input_background)
        .border_1()
        .border_color(ui.input_border)
        .overflow_hidden()
        .font_family(theme::code_font())
        .text_size(px(theme::TEXT_SM))
        .children(rows)
        .into_any_element()
}

pub(in crate::agents::ui::cards) fn render_plan(
    id: &str,
    blocks: &Arc<Vec<Block>>,
    ui: UiColors,
    cx: &mut Context<ClaudeChat>,
) -> AnyElement {
    div()
        .id(SharedString::from(format!("claude-plan-{id}")))
        .max_h(px(PLAN_MAX_HEIGHT))
        .overflow_y_scroll()
        .px(px(10.))
        .py(px(8.))
        .rounded(px(ui::RADIUS_SM))
        .bg(ui.input_background)
        .border_1()
        .border_color(ui.input_border)
        .text_size(px(theme::TEXT_MD))
        .child(markdown::render(blocks, ui.foreground, Theme::get(cx)))
        .into_any_element()
}
