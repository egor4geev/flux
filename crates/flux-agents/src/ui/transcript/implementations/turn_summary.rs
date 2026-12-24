//! The end of a turn that changed files: how it went, the files, Review and Rollback.

use flux_agent::EntryId;
use flux_agent::session::{TurnFile, TurnSummary};
use gpui::prelude::*;
use gpui::{AnyElement, Div, FontWeight, SharedString, Stateful, div, px};

use crate::chat::AgentChatEvent;
use crate::model::transcript::{format_duration, relative, turn_cost, turn_label};
use crate::ui::transcript::{CARD_RADIUS, Renderer, counts_label, small_button, turn_mark};
use flux_base::components::{self as ui, RADIUS_MD, RADIUS_SM};
use flux_base::i18n::{tr, trf, trn};
use flux_base::icons::{IconName, file_icon, icon};
use flux_base::motion;
use flux_base::theme::{self, UiColors};
use flux_editor::api::Location;

impl Renderer<'_> {
    pub(in crate::ui::transcript) fn done_card(
        &self,
        id: EntryId,
        summary: &TurnSummary,
        files: &[TurnFile],
    ) -> AnyElement {
        let ui = self.ui;
        let rows = files
            .iter()
            .enumerate()
            .map(|(index, file)| self.done_file(id, index, file));
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .px(px(12.))
            .py(px(10.))
            .rounded(px(CARD_RADIUS))
            .border_1()
            .border_color(ui.divider)
            .bg(ui.input_background)
            .child(self.done_head(id, summary, files))
            .child(
                div()
                    .mt(px(8.))
                    .pt(px(6.))
                    .border_t_1()
                    .border_color(ui.divider)
                    .flex()
                    .flex_col()
                    .children(rows),
            )
            .children(turn_cost(summary).map(|cost| {
                div()
                    .mt(px(4.))
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.text_muted)
                    .child(cost)
            }))
            .into_any_element()
    }

    fn done_head(&self, id: EntryId, summary: &TurnSummary, files: &[TurnFile]) -> Div {
        let ui = self.ui;
        let (name, color) = turn_mark(summary, ui);
        let title = match summary.is_error {
            true => turn_label(summary),
            false => trf("Done in {0}", &[&format_duration(summary.duration)]),
        };
        let added = files.iter().map(|file| file.added).sum();
        let removed = files.iter().map(|file| file.removed).sum();
        let problems = summary.new_lsp_errors.map(|count| match count {
            0 => (tr("0 new LSP errors").to_string(), ui.text_muted),
            _ => (
                trn(count, "{n} new LSP error", "{n} new LSP errors"),
                ui.error,
            ),
        });
        let (review, rollback) = (self.chat.clone(), self.chat.clone());
        let facts = div()
            .flex()
            .flex_wrap()
            .whitespace_nowrap()
            .items_center()
            .gap_x(px(6.))
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.text_muted)
            .child(trn(files.len(), "{n} file", "{n} files"))
            .child("·")
            .child(counts_label(added, removed, ui))
            .children(problems.map(|(text, color)| {
                div()
                    .flex()
                    .gap(px(6.))
                    .child("·")
                    .child(div().text_color(color).child(text))
            }));
        div()
            .w_full()
            .flex()
            .flex_wrap()
            .whitespace_nowrap()
            .items_center()
            .gap(px(9.))
            .child(icon(name, color).size(px(16.)))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ui.foreground)
                    .child(title),
            )
            .child(facts)
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .gap(px(4.))
                    .child(
                        head_button(
                            ("claude-done-review", id),
                            IconName::Diff,
                            tr("Review"),
                            true,
                            ui,
                        )
                        .on_click(move |_, window, cx| {
                            review
                                .update(cx, |chat, cx| chat.review_turn(id, None, window, cx))
                                .ok();
                        }),
                    )
                    .when(self.can_rollback, |buttons| {
                        buttons.child(
                            head_button(
                                ("claude-done-rollback", id),
                                IconName::Rollback,
                                tr("Rollback"),
                                false,
                                ui,
                            )
                            .on_click(move |_, window, cx| {
                                rollback
                                    .update(cx, |chat, cx| chat.rollback_turn(id, None, window, cx))
                                    .ok();
                            }),
                        )
                    }),
            )
    }

    /// A changed file: its path (a link) and counts; diff and rollback under the pointer.
    fn done_file(&self, turn_end: EntryId, index: usize, file: &TurnFile) -> AnyElement {
        let ui = self.ui;
        let key = (turn_end as usize) * 64 + index;
        let group: SharedString = format!("claude-done-file-{key}").into();
        let path = relative(&file.path, self.root);
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", &path));
        let location = Location {
            path: file.path.clone(),
            line: 0,
            start: 0,
            end: 0,
        };
        let open = self.chat.clone();
        let review = {
            let (chat, path) = (self.chat.clone(), file.path.clone());
            small_button(("claude-done-file-diff", key), IconName::Diff, ui)
                .tooltip(ui::tooltip(tr("Show Diff"), None))
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    let path = Some(path.clone());
                    chat.update(cx, |chat, cx| chat.review_turn(turn_end, path, window, cx))
                        .ok();
                })
        };
        let rollback = self.can_rollback.then(|| {
            let (chat, path) = (self.chat.clone(), file.path.clone());
            small_button(("claude-done-file-rollback", key), IconName::Rollback, ui)
                .tooltip(ui::tooltip(tr("Rollback"), None))
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    let path = Some(path.clone());
                    chat.update(cx, |chat, cx| {
                        chat.rollback_turn(turn_end, path, window, cx)
                    })
                    .ok();
                })
        });
        div()
            .id(("claude-done-file", key))
            .group(group.clone())
            .relative()
            .h(px(26.))
            .mx(px(-6.))
            .px(px(6.))
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(7.))
            .rounded(px(RADIUS_SM))
            .text_size(px(theme::TEXT_MD))
            .text_color(ui.text_soft)
            .cursor_pointer()
            .hover(move |style| style.bg(ui.hover))
            .child(file_icon(name, &ui).render().size(px(14.)))
            .child(div().min_w_0().truncate().child(name.to_string()))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(folder.to_string()),
            )
            .when(file.created, |row| row.child(ui::tag(tr("new file"), ui)))
            .child(
                div()
                    .id(("claude-done-file-counts", key))
                    .flex_none()
                    .min_w(px(46.))
                    .flex()
                    .justify_end()
                    .group_hover(group.clone(), |style| style.opacity(0.))
                    .child(counts_label(file.added, file.removed, ui)),
            )
            // Under the pointer the actions fade in over the counts (an id keeps the fade).
            .child(
                div()
                    .id(("claude-done-file-actions", key))
                    .absolute()
                    .right(px(2.))
                    .flex()
                    .opacity(0.)
                    .group_hover(group, |style| style.opacity(1.))
                    .child(review)
                    .children(rollback),
            )
            .on_click(move |_, _, cx| {
                let location = location.clone();
                open.update(cx, |_, cx| cx.emit(AgentChatEvent::OpenLocation(location)))
                    .ok();
            })
            .into_any_element()
    }
}

fn head_button(
    id: impl Into<gpui::ElementId>,
    name: IconName,
    label: &'static str,
    framed: bool,
    ui: UiColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(28.))
        .px(px(11.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(RADIUS_MD))
        .border_1()
        .border_color(match framed {
            true => ui.divider,
            false => gpui::transparent_black(),
        })
        .when(framed, |button| button.bg(ui.editor))
        .text_size(px(theme::TEXT_MD))
        .text_color(if framed { ui.foreground } else { ui.text_soft })
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover))
        .active(motion::press)
        .child(icon(name, ui.text_muted).size(px(14.)))
        .child(label)
}
