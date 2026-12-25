//! An edit of the agent's: the file, the counts, the change itself, and what to do with it.

use flux_agent::{EntryId, ToolCall, ToolEntry, ToolState};
use gpui::prelude::*;
use gpui::{AnyElement, Div, Stateful, div, px};
use serde_json::Value;

use crate::chat::AgentChatEvent;
use crate::model::transcript::{
    CallPath, LineKind, PatchLine, patch_counts, patch_lines, relative, tool_summary,
};
use crate::ui::blocks::step_chevron;
use crate::ui::transcript::implementations::timeline::is_running;
use crate::ui::transcript::{CARD_RADIUS, Renderer, counts_label, pulse, state_mark};
use flux_base::components::{self as ui, RADIUS_XS};
use flux_base::i18n::tr;
use flux_base::icons::{IconName, file_icon, icon};
use flux_base::motion;
use flux_base::theme::{self, UiColors};
use flux_editor::api::Location;

/// Diff lines an edit card shows before "Show more".
const PREVIEW_LINES: usize = 8;

/// The buttons under an edit card: their height, and the width of one that has room for its icon only.
const FOOT_BUTTON_HEIGHT: f32 = 26.;
const FOOT_BUTTON_ICON_WIDTH: f32 = 31.;

impl Renderer<'_> {
    pub(in crate::ui::transcript) fn edit_card(&self, id: EntryId, tool: &ToolEntry) -> AnyElement {
        let ui = self.ui;
        if tool.state == ToolState::Denied {
            return self.declined(id, tool);
        }
        let structured = tool
            .result
            .as_ref()
            .and_then(|result| result.structured.as_ref());
        let created = matches!(tool.call, ToolCall::Write { .. })
            && structured.is_some_and(|result| result["type"] == "create");
        let counts = match (structured.and_then(patch_counts), &tool.call) {
            (Some((added, removed)), _) if added > 0 || removed > 0 => Some((added, removed)),
            (_, ToolCall::Write { content, .. }) if created => Some((content.lines().count(), 0)),
            _ => None,
        };
        let body = self.edit_body(id, tool, structured);
        let toggle = body.is_some().then(|| self.state.expanded(id, true));
        let open = toggle == Some(true);
        let head = self.edit_head(id, tool, created, counts, toggle);
        let foot = (tool.state == ToolState::Done && tool.call_path().is_some())
            .then(|| self.edit_foot(id, tool));
        let body = body.map(|body| {
            div()
                .border_t_1()
                .border_color(ui.divider)
                .child(body)
                .into_any_element()
        });
        let card = div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(px(CARD_RADIUS))
            .border_1()
            .border_color(ui.divider)
            .bg(ui.editor)
            .child(head)
            .children(self.fold(id, open, body))
            .children(foot);
        match self.allowed(tool) {
            Some(note) => div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(card)
                .child(note)
                .into_any_element(),
            None => card.into_any_element(),
        }
    }

    fn edit_head(
        &self,
        id: EntryId,
        tool: &ToolEntry,
        created: bool,
        counts: Option<(usize, usize)>,
        toggle: Option<bool>,
    ) -> Stateful<Div> {
        let ui = self.ui;
        let path = tool.call_path().map(|path| relative(path, self.root));
        let path = path.unwrap_or_else(|| tool_summary(tool, self.root, self.tasks).detail);
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", &path));
        let mark = match is_running(tool.state) {
            true => pulse(("claude-edit-pulse", id), ui),
            false => file_icon(name, &ui)
                .render()
                .size(px(14.))
                .into_any_element(),
        };
        div()
            .id(("claude-edit", id))
            .min_h(px(36.))
            .min_w_0()
            .px(px(12.))
            .flex()
            .items_center()
            .gap(px(7.))
            .rounded_t(px(CARD_RADIUS - 1.))
            .when(toggle == Some(false), |head| {
                head.rounded_b(px(CARD_RADIUS - 1.))
            })
            .text_size(px(theme::TEXT_MD))
            .child(mark)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(ui.text_soft)
                    .child(name.to_string()),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(folder.to_string()),
            )
            .when(created, |head| head.child(ui::tag(tr("new file"), ui)))
            .children(counts.map(|(added, removed)| counts_label(added, removed, ui)))
            .children(state_mark(tool.state, ui))
            .when_some(toggle, |head, open| {
                head.cursor_pointer()
                    .hover(move |style| style.bg(ui.hover))
                    .child(step_chevron(open, ui))
                    .on_click(self.toggle(id, open))
            })
    }

    /// Show Diff, Rollback, Open.
    fn edit_foot(&self, id: EntryId, tool: &ToolEntry) -> Div {
        let ui = self.ui;
        let diff = self.chat.clone();
        let rollback = self.chat.clone();
        let open = self.chat.clone();
        let location = Location {
            path: tool.call_path().map(Into::into).unwrap_or_default(),
            line: tool_summary(tool, self.root, self.tasks).line.unwrap_or(0),
            start: 0,
            end: 0,
        };
        div()
            .w_full()
            .min_w_0()
            .flex()
            .overflow_hidden()
            .gap(px(2.))
            .px(px(5.))
            .py(px(3.))
            .border_t_1()
            .border_color(ui.divider)
            .child(
                foot_button(
                    ("claude-edit-diff", id),
                    IconName::Diff,
                    tr("Show Diff"),
                    1.,
                    ui,
                )
                .on_click(move |_, window, cx| {
                    diff.update(cx, |chat, cx| chat.diff_edit(id, window, cx))
                        .ok();
                }),
            )
            .when(self.can_rollback, |foot| {
                foot.child(
                    foot_button(
                        ("claude-edit-rollback", id),
                        IconName::Rollback,
                        tr("Rollback"),
                        100.,
                        ui,
                    )
                    .on_click(move |_, window, cx| {
                        rollback
                            .update(cx, |chat, cx| chat.rollback_edit(id, window, cx))
                            .ok();
                    }),
                )
            })
            .child(div().flex_1())
            .child(
                foot_button(
                    ("claude-edit-open", id),
                    IconName::ArrowUpRight,
                    tr("Open File"),
                    10_000.,
                    ui,
                )
                .on_click(move |_, _, cx| {
                    let location = location.clone();
                    open.update(cx, |_, cx| cx.emit(AgentChatEvent::OpenLocation(location)))
                        .ok();
                }),
            )
    }

    /// The change, or why it didn't happen.
    fn edit_body(
        &self,
        id: EntryId,
        tool: &ToolEntry,
        structured: Option<&Value>,
    ) -> Option<AnyElement> {
        let result = || {
            self.result_body(id, tool)
                .map(|body| div().p(px(8.)).child(body).into_any_element())
        };
        if tool.state == ToolState::Failed {
            return result();
        }
        let mut lines = structured.map(patch_lines).unwrap_or_default();
        // A new file: its text as added lines.
        if lines.is_empty()
            && tool.state == ToolState::Done
            && let ToolCall::Write { content, .. } = &tool.call
        {
            lines = content
                .lines()
                .enumerate()
                .map(|(index, text)| PatchLine {
                    kind: LineKind::Added,
                    old: None,
                    new: Some(index + 1),
                    text: text.to_string(),
                })
                .collect();
        }
        if lines.is_empty() {
            return result();
        }
        Some(self.patch(id, &lines))
    }

    /// Removed and added lines with their numbers, hunks apart; the first few until the user asks
    /// for all.
    fn patch(&self, id: EntryId, lines: &[PatchLine]) -> AnyElement {
        let shown = match self.state.unclipped.contains(&id) {
            true => lines.len(),
            false => lines.len().min(PREVIEW_LINES),
        };
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .py_1()
                    .font_family(theme::code_font())
                    .text_size(px(12.))
                    .line_height(px(20.))
                    .children(lines[..shown].iter().map(|line| patch_line(line, self.ui))),
            )
            .children((shown < lines.len()).then(|| {
                div()
                    .px(px(12.))
                    .pb(px(6.))
                    .child(self.show_more(id, lines.len() - shown))
            }))
            .into_any_element()
    }
}

/// A line of a change: its number, its sign, its text on the change's color.
pub(crate) fn patch_line(line: &PatchLine, ui: UiColors) -> Div {
    let (background, sign, mark, color) = match line.kind {
        LineKind::Added => (Some(ui.success), "+", ui.success, ui.foreground),
        LineKind::Removed => (Some(ui.error), "−", ui.error, ui.foreground),
        LineKind::Context => (None, " ", ui.text_muted, ui.text_muted),
        LineKind::Gap => (None, "⋯", ui.dim, ui.dim),
    };
    let number = line.new.or(line.old).map(|number| number.to_string());
    div()
        .flex()
        .when_some(background, |row, color| row.bg(UiColors::tint(color, 0.1)))
        .child(
            div()
                .flex_none()
                .w(px(36.))
                .pr(px(6.))
                .flex()
                .justify_end()
                .text_color(ui.dim)
                .children(number),
        )
        .child(div().flex_none().w(px(16.)).text_color(mark).child(sign))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .whitespace_nowrap()
                .overflow_hidden()
                .text_color(color)
                .child(line.text.replace('\t', "    ")),
        )
}

/// A button under an edit card. In a narrow one the names go, whole, from the button that `yields` the
/// most: a name without room for all of it wraps under its icon, out of the button's single line. The
/// last item gives the name some slack: the other buttons lose a point too while one shrinks.
fn foot_button(
    id: impl Into<gpui::ElementId>,
    name: IconName,
    label: &'static str,
    yields: f32,
    ui: UiColors,
) -> Stateful<Div> {
    let mut button = div().id(id);
    button.style().flex_shrink = Some(yields);
    button
        .min_w(px(FOOT_BUTTON_ICON_WIDTH))
        .h(px(FOOT_BUTTON_HEIGHT))
        .pl(px(9.))
        // With the slack, as much as on the left.
        .pr(px(2.))
        .flex()
        .flex_wrap()
        .overflow_hidden()
        .gap_x(px(6.))
        .rounded(px(RADIUS_XS))
        .text_size(px(theme::TEXT_SM))
        .line_height(px(FOOT_BUTTON_HEIGHT))
        .text_color(ui.text_soft)
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
        .active(motion::press)
        .tooltip(ui::tooltip(label, None))
        .child(
            div()
                .flex_none()
                .h(px(FOOT_BUTTON_HEIGHT))
                .flex()
                .items_center()
                .child(icon(name, ui.text_muted).flex_none().size(px(13.))),
        )
        .child(div().flex_none().whitespace_nowrap().child(label))
        .child(div().flex_none().size(px(1.)))
}
