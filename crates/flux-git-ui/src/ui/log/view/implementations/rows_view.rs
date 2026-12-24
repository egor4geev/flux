use std::ops::Range;

use flux_git::LogFilter;
use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, MouseButton, MouseDownEvent, SharedString, Stateful,
    Window, div, px, uniform_list,
};

use crate::graph;
use crate::model::log::view::{Label, LogColumns, LogScope, empty_history, format_time};
use crate::push_dialog::now_seconds;
use crate::ui::log::view::GitLogView;
use crate::ui::rows::{self, ChipKind, RowLook, chip};
use flux_base::components as ui;
use flux_base::i18n::tr;
use flux_base::icons::IconName;
use flux_base::motion::{self, unfold_style};
use flux_base::theme::{self, Theme, UiColors};

/// The next page is read when the list shows a row this close to its end.
pub(in crate::ui::log::view) const PREFETCH: usize = 200;

/// Chips on a commit's row before "+N".
const MAX_LABELS: usize = 2;

/// A row of a history: two lines.
const TALL: f32 = 44.;

impl GitLogView {
    pub(in crate::ui::log::view) fn row_height(&self, cx: &App) -> f32 {
        match self.scope {
            LogScope::All => rows::row_height(cx),
            _ => TALL,
        }
    }

    pub(in crate::ui::log::view) fn render_list(
        &self,
        columns: LogColumns,
        focused: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.commits.is_empty() {
            return self.render_empty(cx);
        }
        let now = now_seconds();
        let list = uniform_list(
            "git-log-rows",
            self.commits.len(),
            cx.processor(move |this, range: Range<usize>, window, cx| {
                if range.end + PREFETCH >= this.commits.len() && !this.loading && !this.exhausted {
                    this.load_page(cx);
                }
                range
                    .map(|index| {
                        let row = this.row(index, focused, cx);
                        let row = match this.scope {
                            LogScope::All => this.fill_row(row, index, columns, now, cx),
                            _ => this.fill_history_row(row, index, now, cx),
                        };
                        this.unfolding(row, index, window)
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(self.scroll.clone())
        .size_full();
        div()
            .size_full()
            .px(px(6.))
            .pt_1()
            .child(list)
            .into_any_element()
    }

    /// What stands in place of the commits when there are none.
    fn render_empty(&self, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        if self.git.read(cx).repos().get(self.repo).is_none() {
            let title = tr("Not a Git repository");
            return ui::empty_state(IconName::Branch, title, "", ui)
                .size_full()
                .into_any_element();
        }
        if let Some(error) = &self.error {
            let title = tr("Couldn’t read the history");
            let retry = ui::text_button("git-log-retry", tr("Retry"), false, ui)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.reload(cx)));
            return ui::empty_state(IconName::Warning, title, error.clone(), ui)
                .size_full()
                .child(retry)
                .into_any_element();
        }
        if self.loading {
            let row = rows::row_height(cx);
            let bars = [290., 230.].into_iter().cycle().take(14).map(|width| {
                div()
                    .h(px(row))
                    .flex()
                    .items_center()
                    .child(ui::skeleton(width, ui))
            });
            let bars = div()
                .size_full()
                .overflow_hidden()
                .px(px(16.))
                .pt(px(6.))
                .children(bars);
            // A quick reading shows nothing in between.
            return motion::Appear::fade()
                .delay(std::time::Duration::from_millis(200))
                .apply("git-log-skeleton", bars);
        }
        if self.filter != LogFilter::default() {
            let title = tr("No commits match the filters");
            let reset = ui::text_button("git-log-reset-all", tr("Reset Filters"), false, ui)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.reset_filters(cx)));
            return ui::empty_state(IconName::Search, title, "", ui)
                .size_full()
                .child(reset)
                .into_any_element();
        }
        let (title, detail) = empty_history(&self.scope);
        ui::empty_state(IconName::GitLog, title, detail, ui)
            .size_full()
            .into_any_element()
    }

    /// The frame of a commit's row with its clicks.
    fn row(&self, index: usize, focused: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let look = RowLook {
            selected: self.selected.contains(&index),
            focused,
        };
        rows::row(("git-log-row", index), look, Theme::ui(cx), cx)
            .h(px(self.row_height(cx)))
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
    }

    /// A commit a reading brought unfolds (`replace_rows`).
    fn unfolding(&self, row: Stateful<Div>, index: usize, window: &Window) -> AnyElement {
        let since = self.arrivals.get(&self.commits[index].oid);
        let unfold = since.map_or(1., |since| motion::animate(*since, motion::SMOOTH, window));
        unfold_style(row, unfold).into_any_element()
    }

    /// "graph │ chips message │ author │ date".
    fn fill_row(
        &self,
        row: Stateful<Div>,
        index: usize,
        columns: LogColumns,
        now: i64,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let ui = Theme::ui(cx);
        let commit = &self.commits[index];
        let head = self.head.as_deref() == Some(commit.oid.as_str());
        // Merges and other branches' commits stand back: what this branch did reads first.
        let quiet = commit.parents.len() > 1 || self.reach.foreign(index);
        let color = if quiet { ui.text_muted } else { ui.foreground };
        let labels = self.labels.get(&commit.oid).map_or(&[][..], Vec::as_slice);
        let detached = head && !labels.iter().any(|label| label.current);
        let column = |width: f32, text: String| {
            div()
                .flex_none()
                .w(px(width))
                .truncate()
                .text_size(px(12.))
                .text_color(ui.text_muted)
                .child(text)
        };
        row.pl(px(0.))
            .gap(px(6.))
            .children(self.render_graph(index, head, ui, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .children(render_chips(index, labels, detached, ui))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(80.))
                            .truncate()
                            // Plugins' links: `TRACK-142` goes to its task.
                            .child(flux_base::links::linked_plain(
                                ("git-log-summary", index),
                                commit.summary.clone().into(),
                                gpui::font(theme::ui_font()),
                                color,
                                cx,
                            )),
                    ),
            )
            .when(columns.author > 0., |row| {
                row.child(column(columns.author, commit.author.clone()))
            })
            .child(column(columns.date, format_time(now, commit.author_time)).text_right())
    }

    fn render_graph(&self, index: usize, head: bool, ui: UiColors, cx: &App) -> Option<AnyElement> {
        let height = self.row_height(cx);
        if self.has_gaps() {
            return Some(graph::dot(height, &ui));
        }
        let row = self.graph.row(index)?;
        let width = graph::cell_width(row, self.graph.width());
        Some(graph::render_cell(row, width, height, head, &ui))
    }
}

/// At most two chips, then their count: the message keeps its room.
fn render_chips(index: usize, labels: &[Label], detached: bool, ui: UiColors) -> Option<Div> {
    if labels.is_empty() && !detached {
        return None;
    }
    let more = labels.len().saturating_sub(MAX_LABELS);
    let names: Vec<&str> = labels
        .iter()
        .skip(MAX_LABELS)
        .map(|label| label.name.as_ref())
        .collect();
    let names: SharedString = names.join(", ").into();
    Some(
        div()
            .flex_none()
            .max_w(gpui::relative(0.56))
            .min_w_0()
            .flex()
            .items_center()
            .gap_1()
            .overflow_hidden()
            .children(detached.then(|| chip("HEAD", ChipKind::Current, ui)))
            .children(labels.iter().take(MAX_LABELS).map(|label| {
                chip(
                    label.name.clone(),
                    ChipKind::of(label.kind, label.current),
                    ui,
                )
            }))
            .when(more > 0, |chips| {
                chips.child(
                    div()
                        .id(("git-log-more-labels", index))
                        .flex_none()
                        .text_size(px(11.))
                        .text_color(ui.text_muted)
                        .tooltip(ui::tooltip(names, None))
                        .child(format!("+{more}")),
                )
            }),
    )
}
