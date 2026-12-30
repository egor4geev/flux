//! The tests of a run: the whole run first, then the groups with their tests.

use flux_run::{TestFilter, TestRow, TestRun, TestStatus};
use gpui::prelude::*;
use gpui::{AnyElement, Context, Window, div, px, uniform_list};

use crate::base::i18n::tr;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::run::model::tabs::RunTab;
use crate::run::ui::panel::RunPanel;

const ROW_HEIGHT: f32 = 26.;

impl RunPanel {
    pub(in crate::run::ui::panel) fn render_tests(
        &self,
        tab: &RunTab,
        run: &TestRun,
        _: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ui = Theme::ui(cx);
        let rows = run.rows(TestFilter::All, "", &Default::default());
        let (id, shown, all) = (tab.id, tab.shown.clone(), run.counts().status());
        uniform_list(
            "run-tests",
            rows.len() + 1,
            cx.processor(move |_, range: std::ops::Range<usize>, _, cx| {
                range
                    .map(|index| {
                        let row = index.checked_sub(1).and_then(|index| rows.get(index));
                        let test = row.map(|row| row.id.clone());
                        let label = row.map_or(tr("All tests"), |row| row.label.as_str());
                        let selected = shown == test;
                        render_row(index, label, row, all, selected, ui).on_click(
                            cx.listener(move |this, _, _, cx| this.show_test(id, test.clone(), cx)),
                        )
                    })
                    .collect()
            }),
        )
        .track_scroll(self.list.clone())
        .size_full()
        .into_any_element()
    }
}

fn render_row(
    index: usize,
    label: &str,
    row: Option<&TestRow>,
    all: Option<TestStatus>,
    selected: bool,
    ui: UiColors,
) -> gpui::Stateful<gpui::Div> {
    let status = row.map_or(all, |row| row.status);
    let is_test = row.is_some_and(|row| row.group.is_none());
    let (name, color) = match status {
        Some(TestStatus::Passed) => (IconName::CheckCircle, ui.success),
        Some(TestStatus::Failed) => (IconName::XCircle, ui.error),
        Some(TestStatus::Skipped) => (IconName::SkipCircle, ui.text_muted),
        Some(TestStatus::Running) => (IconName::Refresh, ui.accent),
        None => (IconName::Dot, ui.text_muted),
    };
    div()
        .id(index)
        .w_full()
        .h(px(ROW_HEIGHT))
        .pl(px(if is_test { 26. } else { 10. }))
        .pr(px(10.))
        .flex()
        .items_center()
        .gap_1p5()
        .text_size(px(theme::TEXT_SM))
        .when(selected, |row| row.bg(ui.list_selected))
        .hover(|row| row.bg(ui.hover))
        .child(icon(name, color).size(px(13.)))
        .child(div().flex_1().min_w_0().truncate().child(label.to_string()))
        .children(row.and_then(|row| row.time).map(|time| {
            div()
                .text_color(ui.text_muted)
                .child(crate::i18n::trf("{0} ms", &[&time.as_millis()]))
        }))
}
