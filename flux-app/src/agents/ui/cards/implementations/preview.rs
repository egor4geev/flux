use std::sync::Arc;

use gpui::prelude::*;
use gpui::{AnyElement, Context, SharedString, div, px};

use crate::agents::chat::ClaudeChat;
use crate::agents::ui::cards::{PreviewKind, reason_text};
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

/// The first changed block of an edit as removed and added lines (with their 1-based numbers),
/// cut at `max` lines with a "more" line.
fn preview_lines(
    original: &str,
    proposed: &str,
    max: usize,
) -> Vec<(PreviewKind, Option<u32>, String)> {
    let normalize = |text: &str| text.replace("\r\n", "\n");
    let (original, proposed) = (normalize(original), normalize(proposed));
    let hunks = flux_git::diff_lines(&original, &proposed);
    let Some(hunk) = hunks.first() else {
        return Vec::new();
    };
    let old: Vec<&str> = original.lines().collect();
    let new: Vec<&str> = proposed.lines().collect();
    let mut lines = Vec::new();
    for line in hunk.old.clone() {
        lines.push((
            PreviewKind::Removed,
            Some(line + 1),
            old.get(line as usize).copied().unwrap_or("").to_string(),
        ));
    }
    for line in hunk.new.clone() {
        lines.push((
            PreviewKind::Added,
            Some(line + 1),
            new.get(line as usize).copied().unwrap_or("").to_string(),
        ));
    }
    let rest: usize = hunks
        .iter()
        .skip(1)
        .map(|hunk| hunk.old.len() + hunk.new.len())
        .sum();
    let hidden = lines.len().saturating_sub(max) + rest;
    lines.truncate(max);
    if hidden > 0 {
        lines.push((
            PreviewKind::More,
            None,
            trf("… {0} more changed lines", &[&hidden]),
        ));
    }
    lines
}

/// Lines added and removed by an edit.
pub(in crate::agents::ui::cards) fn line_counts(original: &str, proposed: &str) -> (usize, usize) {
    let normalize = |text: &str| text.replace("\r\n", "\n");
    flux_git::diff_lines(&normalize(original), &normalize(proposed))
        .iter()
        .fold((0, 0), |(added, removed), hunk| {
            (added + hunk.new.len(), removed + hunk.old.len())
        })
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn the_preview_shows_the_first_block() {
        let lines = preview_lines("a\nb\nc\n", "a\nB\nc\n", 6);
        assert_eq!(
            lines,
            vec![
                (PreviewKind::Removed, Some(2), "b".to_string()),
                (PreviewKind::Added, Some(2), "B".to_string()),
            ]
        );
        assert_eq!(line_counts("a\nb\n", "a\nB\nC\n"), (2, 1));
        let long: String = (0..20).map(|n| format!("{n}\n")).collect();
        let lines = preview_lines("", &long, 6);
        assert_eq!(lines.len(), 7);
        assert_eq!(lines[6].0, PreviewKind::More);
        let _ = PathBuf::new();
    }
}
