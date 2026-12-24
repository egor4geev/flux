use std::ops::Range;

use flux_git::{FileStatus, LogFilter};
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, MouseButton, MouseDownEvent, SharedString, Window,
    div, px, uniform_list,
};

use crate::graph::{self};
use crate::model::log::view::{LogScope, format_time};
use crate::push_dialog::now_seconds;
use crate::ui::log::view::{GitLogView, render_label, selected_bg, summary_font};
use flux_base::components::{self as ui, RADIUS_SM};
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::motion::{self, unfold_style};
use flux_base::theme::{self, Theme, UiColors};

/// The next page is read when the list shows a row this close to its end.
pub(in crate::ui::log::view) const PREFETCH: usize = 200;

pub(in crate::ui::log::view) const ROW_HEIGHT: f32 = 26.;

const AUTHOR_WIDTH: f32 = 96.;

const DATE_WIDTH: f32 = 112.;

/// Labels shown on a commit's row before "+N".
const MAX_LABELS: usize = 2;

impl GitLogView {
    pub(in crate::ui::log::view) fn render_list(
        &self,
        focused: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        if self.commits.is_empty() {
            let (glyph, text) = if self.git.read(cx).repos().get(self.repo).is_none() {
                (IconName::Branch, tr("Not a Git repository").to_string())
            } else if let Some(error) = &self.error {
                (IconName::Warning, error.to_string())
            } else if self.loading {
                (IconName::History, tr("Reading…").to_string())
            } else if self.filter != LogFilter::default() {
                (
                    IconName::Search,
                    tr("No commits match the filters").to_string(),
                )
            } else {
                (IconName::History, tr("No commits yet").to_string())
            };
            return div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .child(icon(glyph, ui.dim).size(px(20.)))
                .child(div().text_color(ui.text_muted).child(text))
                .into_any_element();
        }
        let now = now_seconds();
        let graph = self.scope == LogScope::All;
        uniform_list(
            "git-log-rows",
            self.commits.len(),
            cx.processor(move |this, range: Range<usize>, window, cx| {
                if range.end + PREFETCH >= this.commits.len() && !this.loading && !this.exhausted {
                    this.load_page(cx);
                }
                range
                    .map(|index| this.render_row(index, graph, focused, now, ui, window, cx))
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(self.scroll.clone())
        .size_full()
        .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::ui::log::view) fn render_row(
        &self,
        index: usize,
        graph: bool,
        focused: bool,
        now: i64,
        ui: UiColors,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let commit = &self.commits[index];
        let selected = self.selected.contains(&index);
        let head = self.head.as_deref() == Some(commit.oid.as_str());
        let labels = self.labels.get(&commit.oid);
        let graph_cell = graph
            .then(|| self.graph.row(index))
            .flatten()
            .map(|row| graph::render_cell(row, ROW_HEIGHT, head, &ui));
        let revision = self.revisions.get(index);
        let renamed = revision
            .filter(|revision| {
                revision.status == FileStatus::Renamed || revision.orig_path.is_some()
            })
            .map(|revision| revision.path.clone());
        let row = div()
            .id(("git-log-row", index))
            .flex_1()
            .min_w_0()
            .h(px(ROW_HEIGHT))
            .pl_1()
            .pr_2()
            .flex()
            .items_center()
            .gap_2()
            .rounded(px(RADIUS_SM))
            .when(!selected, |row| row.hover(|style| style.bg(ui.hover)))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.click_row(index, event, window, cx)
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.secondary_click(index, event.position, window, cx)
                }),
            )
            .children(graph_cell)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap_1()
                    .overflow_hidden()
                    // At most two labels, then their count: the message keeps its room.
                    .children(
                        labels
                            .into_iter()
                            .flatten()
                            .take(MAX_LABELS)
                            .map(|label| render_label(label, ui).into_any_element()),
                    )
                    .children(
                        labels
                            .map(|labels| labels.len())
                            .filter(|count| *count > MAX_LABELS)
                            .map(|count| {
                                div()
                                    .flex_none()
                                    .text_color(ui.dim)
                                    .text_size(px(theme::TEXT_XS))
                                    .child(format!("+{}", count - MAX_LABELS))
                            }),
                    )
                    .when(
                        head && labels.is_none_or(|labels| !labels.iter().any(|l| l.current)),
                        |row| row.child(ui::badge("HEAD", ui.accent)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(80.))
                            .truncate()
                            .text_color(ui.foreground)
                            .when(head, |text| text.font_weight(FontWeight::MEDIUM))
                            // Plugins' links (part 10.3): `TRACK-142` goes to its task.
                            .child(flux_base::links::linked_plain(
                                ("git-log-summary", index),
                                commit.summary.clone().into(),
                                summary_font(head),
                                ui.foreground,
                                cx,
                            )),
                    )
                    .children(renamed.map(|path| div().flex_none().text_color(ui.dim).child(path))),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(AUTHOR_WIDTH))
                    .truncate()
                    .text_color(ui.text_muted)
                    .child(commit.author.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(DATE_WIDTH))
                    .truncate()
                    .text_color(ui.dim)
                    .child(format_time(now, commit.author_time)),
            );
        let row = if selected {
            let id = SharedString::from(format!("git-log-selected-{}", commit.oid));
            selected_bg(row, id, focused, ui)
        } else {
            row.into_any_element()
        };
        // A commit a reading brought unfolds (`replace_rows`).
        let unfold = self
            .arrivals
            .get(&commit.oid)
            .map_or(1., |since| motion::animate(*since, motion::SMOOTH, window));
        unfold_style(div().w_full().px_1().flex().child(row), unfold).into_any_element()
    }
}
