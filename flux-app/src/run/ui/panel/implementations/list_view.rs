//! The list of tests as it is drawn: the filters and the search, the whole run, the groups with
//! their tests, and the edge that makes it wider.

use std::ops::Range;
use std::rc::Rc;

use flux_run::{TestFilter, TestRow, TestStatus};
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, CursorStyle, Div, FontWeight, MouseButton, MouseDownEvent,
    Stateful, Window, div, px, uniform_list,
};

use super::choosing::is_whole_file;
use super::labels::test_time;
use super::tests_list::ROW_HEIGHT;
use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::{tr, trf};
use crate::run::model::tabs::RunTab;
use crate::run::ui::panel::{DraggedTestsEdge, ListSpot, RunPanel, TestsList};

/// In a list narrower than it takes with the filters, the search has a line of its own.
const SEARCH_WIDTH: f32 = 110.;

const FILTERS: [TestFilter; 3] = [TestFilter::All, TestFilter::Failed, TestFilter::Passed];

impl RunPanel {
    pub(in crate::run::ui::panel) fn render_list(
        &self,
        tab: &RunTab,
        list: &TestsList,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        div()
            .key_context("RunTests")
            .track_focus(&self.list_focus)
            .size_full()
            .flex()
            .flex_col()
            .child(self.render_filters(tab, list, cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .px(px(5.))
                    .pb(px(6.))
                    .child(self.render_rows(tab, list, cx))
                    .children(nothing(tab, list, cx).map(|text| {
                        div()
                            .absolute()
                            .top(px(ROW_HEIGHT))
                            .left_0()
                            .right_0()
                            .p_4()
                            .text_center()
                            .text_size(px(theme::TEXT_SM))
                            .text_color(ui.text_muted)
                            .child(text)
                    })),
            )
            .into_any_element()
    }

    fn render_filters(&self, tab: &RunTab, list: &TestsList, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let id = tab.id;
        let failed = tab.tests.as_ref().map_or(0, |run| run.counts().failed);
        let names = [
            tr("All").to_string(),
            match failed {
                0 => tr("Failed tests").to_string(),
                failed => trf("Failed ({0})", &[&failed]),
            },
            tr("Passed tests").to_string(),
        ];
        let parts = names.map(|name| div().px(px(6.)).child(name).into_any_element());
        let chosen = FILTERS.iter().position(|filter| *filter == list.filter);
        let panel = cx.weak_entity();
        let choose = move |index: usize, _: &mut Window, cx: &mut gpui::App| {
            panel
                .update(cx, |this, cx| {
                    if let Some(list) = this.lists.get_mut(&id) {
                        list.choose_filter(FILTERS[index]);
                        cx.notify();
                    }
                })
                .ok();
        };
        div()
            .flex_none()
            .px(px(8.))
            .py(px(6.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .child(
                self.filters
                    .control("run-filter", chosen.unwrap_or(0), 22., parts, choose, ui)
                    .flex_none()
                    .text_size(px(11.5)),
            )
            .child(
                div()
                    .key_context("RunTestsSearch")
                    .flex_1()
                    .min_w(px(SEARCH_WIDTH))
                    .child(list.search.clone()),
            )
    }

    fn render_rows(&self, tab: &RunTab, list: &TestsList, cx: &mut Context<Self>) -> AnyElement {
        let id = tab.id;
        let rows = list.rows.clone();
        let spot = list.spot(tab.shown.as_ref());
        let all = match tab.is_active() {
            true => Some(TestStatus::Running),
            false => {
                let status = tab.tests.as_ref().and_then(|run| run.counts().status());
                // Without a single test the run may still have failed.
                status.or_else(|| tab.is_failed().then_some(TestStatus::Failed))
            }
        };
        let folded = Rc::new(list.folded.clone());
        uniform_list(
            ("run-tests", id as usize),
            rows.len() + 1,
            cx.processor(move |this, range: Range<usize>, window, cx| {
                let ui = Theme::ui(cx);
                let focused = this.list_focus.contains_focused(window, cx);
                let row = |line: usize| {
                    let row = line.checked_sub(1).and_then(|index| rows.get(index));
                    let here = ListSpot::at(&rows, line).unwrap_or_default();
                    let look = match row {
                        None => render_all(line, all, ui),
                        Some(row) if row.group.is_some() => {
                            render_group(line, row, folded.contains(&row.id), ui)
                        }
                        Some(row) => render_test(line, row, ui),
                    };
                    let look = look.when(here == spot, |row| {
                        row.bg(match focused {
                            true => ui.list_selected,
                            false => ui.list_selected_inactive,
                        })
                    });
                    // The gap between two lines is theirs as well.
                    div()
                        .w_full()
                        .h(px(ROW_HEIGHT))
                        .child(listen(look, id, here, cx))
                };
                range.map(row).collect()
            }),
        )
        .track_scroll(list.scroll.clone())
        .size_full()
        .into_any_element()
    }

    /// The edge between the tests and the output: it is dragged, and a double click puts it back.
    pub(in crate::run::ui::panel) fn render_list_edge(
        &self,
        list_width: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let id = "run-tests-edge";
        let ui = Theme::ui(cx);
        let dragged = cx.has_active_drag();
        div()
            .id(id)
            .group(id)
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(list_width - ui::GAP / 2.))
            .w(px(ui::GAP))
            .flex()
            .justify_center()
            .cursor(CursorStyle::ResizeLeftRight)
            .on_mouse_down(MouseButton::Left, ui::keep_focus)
            .on_drag(DraggedTestsEdge, |_, _, _, cx| cx.new(|_| DraggedTestsEdge))
            .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                if event.click_count() == 2 {
                    this.list_share = super::run_panel::LIST_SHARE;
                    cx.notify();
                }
            }))
            .child(
                div()
                    .w(px(2.))
                    .h_full()
                    .bg(ui.focus_border)
                    .opacity(0.)
                    .when(!dragged, |line| {
                        line.group_hover(id, |style| style.opacity(1.))
                    }),
            )
    }
}

/// What a line does under the mouse.
fn listen(
    row: Stateful<Div>,
    id: u64,
    spot: ListSpot,
    cx: &mut Context<RunPanel>,
) -> Stateful<Div> {
    let (clicked, asked) = (spot.clone(), spot);
    row.on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
        let columns = this.fit().columns;
        match &clicked {
            ListSpot::Group(group) => this.toggle_group(id, group, cx),
            spot if event.click_count() == 2 => this.open_spot(id, spot, cx),
            spot => {
                this.choose(id, spot.clone(), window, cx);
                if !columns {
                    this.bring_output(id, true, cx);
                }
            }
        }
    }))
    .on_mouse_down(
        MouseButton::Right,
        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
            cx.stop_propagation();
            window.prevent_default();
            this.choose(id, asked.clone(), window, cx);
            this.open_row_menu(event.position, window, cx);
        }),
    )
}

fn render_line(line: usize, ui: UiColors) -> Stateful<Div> {
    div()
        .id(line)
        .size_full()
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(ui::RADIUS_SM))
        .cursor_pointer()
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.foreground)
        .hover(|row| row.bg(ui.hover))
}

fn render_all(line: usize, status: Option<TestStatus>, ui: UiColors) -> Stateful<Div> {
    render_line(line, ui)
        .child(state_icon(line, status, ui))
        .child(div().font_weight(FontWeight::MEDIUM).child(tr("All tests")))
}

fn render_group(line: usize, row: &TestRow, folded: bool, ui: UiColors) -> Stateful<Div> {
    let chevron = match folded {
        true => IconName::ChevronRight,
        false => IconName::ChevronDown,
    };
    let failed = folded && row.status == Some(TestStatus::Failed);
    render_line(line, ui)
        .tooltip(ui::tooltip(row.label.clone(), None))
        .child(icon(chevron, ui.text_muted).flex_none().size(px(12.)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .child(row.label.clone()),
        )
        // A closed group tells what is in it.
        .when(failed, |group| {
            group.child(state_icon(line, row.status, ui))
        })
        .child(ui::badge(row.group.unwrap_or(0).to_string(), ui.text_muted))
}

fn render_test(line: usize, row: &TestRow, ui: UiColors) -> Stateful<Div> {
    let file = is_whole_file(&row.id);
    let glyph = match file && row.status == Some(TestStatus::Failed) {
        true => icon(IconName::Warning, ui.error)
            .flex_none()
            .size(px(13.5))
            .into_any_element(),
        false => state_icon(line, row.status, ui),
    };
    let label = match file {
        true => tr("The file didn’t run").to_string(),
        false => row.label.clone(),
    };
    render_line(line, ui)
        .pl(px(22.))
        .child(glyph)
        .child(div().flex_1().min_w_0().truncate().child(label))
        .child(
            div()
                .flex_none()
                .font_family(theme::code_font())
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.text_muted)
                .child(match row.time {
                    Some(time) => test_time(time),
                    None => "—".to_string(),
                }),
        )
}

/// How a test is doing. The shapes differ as well as the colors.
pub(super) fn state_icon(line: usize, status: Option<TestStatus>, ui: UiColors) -> AnyElement {
    let (name, color) = match status {
        Some(TestStatus::Passed) => (IconName::CheckCircle, ui.success),
        Some(TestStatus::Failed) => (IconName::XCircle, ui.error),
        Some(TestStatus::Skipped) => (IconName::SkipCircle, ui.text_muted),
        None => (IconName::Dot, ui.text_muted),
        Some(TestStatus::Running) => {
            return div()
                .flex_none()
                .size(px(13.5))
                .flex()
                .items_center()
                .justify_center()
                .child(ui::pulse_dot(("run-test-dot", line), 7., ui.accent))
                .into_any_element();
        }
    };
    icon(name, color)
        .flex_none()
        .size(px(13.5))
        .into_any_element()
}

/// Why there is nothing under "All tests".
fn nothing(tab: &RunTab, list: &TestsList, cx: &gpui::App) -> Option<String> {
    if !list.rows.is_empty() {
        return None;
    }
    let text = match list.filter {
        _ if !list.search.read(cx).is_empty() => tr("No such tests"),
        TestFilter::Failed => tr("No failed tests"),
        TestFilter::Passed => tr("No passed tests"),
        TestFilter::All if tab.is_active() => tr("The tests will be here once they start"),
        TestFilter::All => tr("No tests ran"),
    };
    Some(text.to_string())
}
