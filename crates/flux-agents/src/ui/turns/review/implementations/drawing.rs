//! How the review window looks: its bar, the files on the left, the changes of the file in sight.

use gpui::prelude::*;
use gpui::{
    AnyElement, Context, DismissEvent, Div, ElementId, FontWeight, SharedString, Stateful, div, px,
};

use crate::model::transcript::{LineKind, PatchLine, relative};
use crate::ui::transcript::{counts_label, patch_line};
use crate::ui::turns::review::implementations::review_file::side_by_side;
use crate::ui::turns::review::{ReviewFile, ReviewHunk, TurnReview};
use flux_base::components::{self as ui, RADIUS_MD, RADIUS_SM, RADIUS_XL};
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, file_icon, icon};
use flux_base::motion;
use flux_base::theme::{self, UiColors};

/// How wide the list of files is.
const FILES_WIDTH: f32 = 210.;

/// A change longer than this shows its beginning; the diff tab has it whole.
const MAX_LINES: usize = 400;

impl TurnReview {
    /// The title, one column or two, Rollback and Accept of the whole turn, close.
    pub(in crate::ui::turns::review) fn render_bar(
        &self,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let looks = [
            (tr("One Column"), false, "claude-review-unified"),
            (tr("Side by Side"), true, "claude-review-split"),
        ];
        let look = |(label, split, id): (&'static str, bool, &'static str)| {
            let on = self.side_by_side == split;
            div()
                .id(id)
                .h(px(22.))
                .px(px(10.))
                .flex()
                .items_center()
                .rounded(px(RADIUS_SM))
                .text_size(px(theme::TEXT_SM))
                .text_color(if on { ui.foreground } else { ui.text_muted })
                .when(on, |look| {
                    look.bg(ui.editor).font_weight(FontWeight::MEDIUM)
                })
                .cursor_pointer()
                .child(label)
                .on_click(cx.listener(move |review, _, _, cx| {
                    review.side_by_side = split;
                    cx.notify();
                }))
        };
        let looks = looks.map(look);
        let some = self
            .files
            .as_ref()
            .is_some_and(|files| files.iter().any(|file| !file.hunks.is_empty()));
        div()
            .flex_none()
            .h(px(46.))
            .pl(px(16.))
            .pr(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .border_b_1()
            .border_color(ui.divider)
            .child(icon(IconName::Diff, ui.text_muted).size(px(15.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("Review of Changes")),
            )
            .child(
                div()
                    .flex()
                    .p(px(2.))
                    .rounded(px(RADIUS_MD))
                    .bg(ui.hover)
                    .children(looks),
            )
            .when(self.can_rollback && some, |bar| {
                bar.child(
                    button(
                        "claude-review-rollback",
                        IconName::Rollback,
                        tr("Rollback All"),
                        ui,
                    )
                    .on_click(
                        cx.listener(|review, _, window, cx| review.roll_back(None, window, cx)),
                    ),
                )
            })
            .child(
                ui::primary_button("claude-review-accept", tr("Accept All"), true, ui)
                    .tooltip(ui::tooltip(tr("The changes stay as they are"), None))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
            )
            .child(
                ui::icon_button("claude-review-close", IconName::Close, ui)
                    .tooltip(ui::tooltip(tr("Close"), Some("Esc".into())))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
            )
    }

    pub(in crate::ui::turns::review) fn render_body(
        &self,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let body = div().flex_1().min_h_0().min_w_0().flex();
        let Some(files) = &self.files else {
            return body;
        };
        let content = match self.shown() {
            Some(file) => self.render_file(file, ui, cx),
            None => ui::empty_state(
                IconName::CheckCircle,
                tr("No changes"),
                tr("The files are as they were before the turn."),
                ui,
            )
            .flex_1()
            .into_any_element(),
        };
        body.child(self.render_files(files, ui, cx)).child(content)
    }

    fn render_files(&self, files: &[ReviewFile], ui: UiColors, cx: &mut Context<Self>) -> Div {
        let shown = self.shown().map(|file| &file.path);
        let rows = files.iter().enumerate().map(|(index, file)| {
            let on = shown == Some(&file.path);
            let name = file.path.file_name().unwrap_or_default();
            let name = name.to_string_lossy().into_owned();
            let path = file.path.clone();
            div()
                .id(("claude-review-file", index))
                .h(px(28.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(7.))
                .rounded(px(RADIUS_SM))
                .cursor_pointer()
                .text_color(if on { ui.foreground } else { ui.text_soft })
                .map(|row| match on {
                    true => row.bg(ui.pressed),
                    false => row.hover(move |style| style.bg(ui.hover)),
                })
                .tooltip(ui::tooltip(relative(&file.path, &self.root), None))
                .child(file_icon(&name, &ui).render().size(px(14.)))
                .child(div().flex_1().min_w_0().truncate().child(name))
                .child(counts_label(file.added, file.removed, ui))
                .on_click(cx.listener(move |review, _, _, cx| review.select(path.clone(), cx)))
        });
        div()
            .flex_none()
            .w(px(FILES_WIDTH))
            .p(px(8.))
            .flex()
            .flex_col()
            .gap(px(1.))
            .rounded_bl(px(RADIUS_XL))
            .border_r_1()
            .border_color(ui.divider)
            .bg(ui.input_background)
            .child(
                div()
                    .px(px(8.))
                    .py(px(5.))
                    .truncate()
                    .text_size(px(theme::TEXT_SM))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ui.text_muted)
                    .child(self.title.clone()),
            )
            .child(
                div()
                    .id("claude-review-files")
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .children(rows),
            )
            .child(
                div()
                    .px(px(8.))
                    .py(px(10.))
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(tr(
                        "Reject changes one by one, or edit the file in its tab. What you accept stays, what you reject is rolled back.",
                    )),
            )
    }

    fn render_file(&self, file: &ReviewFile, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let hunks = file.hunks.iter().enumerate();
        let hunks: Vec<_> = hunks
            .map(|(index, hunk)| self.render_hunk(file, index, hunk, ui, cx))
            .collect();
        let same = hunks.is_empty().then(|| {
            div()
                .py(px(20.))
                .text_color(ui.text_muted)
                .child(tr("The file is as it was before the turn."))
        });
        div()
            .id("claude-review-changes")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .rounded_br(px(RADIUS_XL))
            .bg(ui.editor)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .px(px(20.))
                    .py(px(12.))
                    .child(self.render_file_head(file, ui, cx))
                    .children(hunks)
                    .children(same),
            )
            .into_any_element()
    }

    fn render_file_head(&self, file: &ReviewFile, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let path = relative(&file.path, &self.root);
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", &path));
        let rolled = file.path.clone();
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(file_icon(name, &ui).render().size(px(15.)))
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::SEMIBOLD)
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
            .when(self.can_rollback && !file.hunks.is_empty(), |head| {
                head.child(
                    button(
                        "claude-review-file-rollback",
                        IconName::Rollback,
                        tr("Rollback"),
                        ui,
                    )
                    .on_click(cx.listener(move |review, _, window, cx| {
                        review.roll_back(Some(rolled.clone()), window, cx)
                    })),
                )
            })
            .child(
                button("claude-review-diff", IconName::Diff, tr("Show Diff"), ui)
                    .on_click(cx.listener(|review, _, _, cx| review.open_diff(cx))),
            )
            .child(
                button(
                    "claude-review-open",
                    IconName::ArrowUpRight,
                    tr("Open File"),
                    ui,
                )
                .on_click(cx.listener(|review, _, _, cx| review.open_file(cx))),
            )
    }

    /// A change: its place, Reject and Accept, its lines; an accepted one is only its line.
    fn render_hunk(
        &self,
        file: &ReviewFile,
        index: usize,
        hunk: &ReviewHunk,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let accepted = self.is_accepted(file, index);
        let reject = (self.can_rollback && !accepted).then(|| {
            button(
                ("claude-review-reject", index),
                IconName::Close,
                tr("Reject"),
                ui,
            )
            .on_click(cx.listener(move |review, _, _, cx| review.reject(index, cx)))
        });
        let accept = button(
            ("claude-review-accept-hunk", index),
            IconName::Check,
            if accepted {
                tr("Accepted")
            } else {
                tr("Accept")
            },
            ui,
        )
        .when(!accepted, |accept| {
            accept.bg(ui.editor).border_color(ui.divider)
        })
        .on_click(cx.listener(move |review, _, _, cx| review.accept(index, cx)));
        let head = div()
            .h(px(36.))
            .pl(px(12.))
            .pr(px(5.))
            .flex()
            .items_center()
            .gap(px(4.))
            .rounded_t(px(RADIUS_MD))
            .when(accepted, |head| head.rounded_b(px(RADIUS_MD)))
            .bg(ui.input_background)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_family(theme::code_font())
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .child(place(hunk)),
            )
            .children(reject)
            .child(accept);
        let lines = (!accepted).then(|| {
            let hidden = hunk.lines.len().saturating_sub(MAX_LINES);
            let shown = &hunk.lines[..hunk.lines.len() - hidden];
            div()
                .py(px(3.))
                .border_t_1()
                .border_color(ui.divider)
                .font_family(theme::code_font())
                .text_size(px(12.))
                .line_height(px(20.))
                .map(|lines| match self.side_by_side {
                    true => lines.children(side_by_side(shown).into_iter().map(|(old, new)| {
                        div()
                            .flex()
                            .child(half(old, false, ui))
                            .child(half(new, true, ui).border_l_1().border_color(ui.divider))
                    })),
                    false => lines.children(shown.iter().map(|line| patch_line(line, ui))),
                })
                .when(hidden > 0, |lines| {
                    lines.child(
                        div()
                            .px(px(12.))
                            .text_color(ui.text_muted)
                            .child(trf("… {0} more changed lines", &[&hidden])),
                    )
                })
        });
        div()
            .flex_none()
            .flex()
            .flex_col()
            .rounded(px(RADIUS_MD))
            .border_1()
            .border_color(ui.divider)
            .child(head)
            .children(lines)
    }
}

/// "@@ −118,7 +118,9 @@", the lines of the change in the two texts.
fn place(hunk: &ReviewHunk) -> String {
    let span = |number: fn(&PatchLine) -> Option<usize>, start: u32| {
        let mut numbers = hunk.lines.iter().filter_map(number);
        let first = numbers.next().unwrap_or(start as usize);
        let count = hunk.lines.iter().filter_map(number).count();
        format!("{first},{count}")
    };
    format!(
        "@@ −{} +{} @@",
        span(|line| line.old, hunk.hunk.old.start),
        span(|line| line.new, hunk.hunk.new.start)
    )
}

/// A side of a line in two columns, with the side's own number.
fn half(line: Option<&PatchLine>, new: bool, ui: UiColors) -> Div {
    let cell = div().w(gpui::relative(0.5)).min_w_0();
    match line {
        Some(line) => {
            let mut line = line.clone();
            if line.kind == LineKind::Context && !new {
                line.new = None;
            }
            cell.child(patch_line(&line, ui))
        }
        None => cell.bg(UiColors::tint(ui.foreground, 0.03)),
    }
}

fn button(
    id: impl Into<ElementId>,
    name: IconName,
    label: impl Into<SharedString>,
    ui: UiColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(26.))
        .px(px(9.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(RADIUS_SM))
        .border_1()
        .border_color(gpui::transparent_black())
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.text_soft)
        .cursor_pointer()
        .hover(move |style| style.bg(ui.hover).text_color(ui.foreground))
        .active(motion::press)
        .child(icon(name, ui.text_muted).size(px(13.)))
        .child(label.into())
}
