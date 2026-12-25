use flux_flow::{Flow, NodeId, NodeKind, RunIoSnapshot, RunLogEntry, RunStatus};
use gpui::prelude::*;
use gpui::{
    AnyElement, Context, Div, FontWeight, Hsla, MouseButton, SharedString, Stateful, div, px,
};

use crate::model::summary::{now_unix, past_time_label};
use crate::summary::localized_run_summary;
use crate::ui::editor::{
    FlowsView, PulseTab, format_duration_ms, port_label_for_node, run_status_label,
};
use crate::ui::overlays::implementations::panels::list_note;
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, UiColors};

/// How many of the last runs the Pulse lists.
const SHOWN_RUNS: usize = 40;

/// A run's color in the list and on its dot.
fn run_color(status: &RunStatus, ui: UiColors) -> Hsla {
    match status {
        RunStatus::Completed => ui.success,
        RunStatus::Paused | RunStatus::WaitingApproval => ui.warning,
        RunStatus::Failed => ui.error,
        RunStatus::Running => ui.accent,
        _ => ui.text_muted,
    }
}

/// How long the run worked, all its steps together.
fn run_duration_ms(run: &RunLogEntry) -> u64 {
    if run.step_durations_ms.is_empty() {
        run.finished_at_unix.saturating_sub(run.started_at_unix) * 1000
    } else {
        run.step_durations_ms.iter().map(|(_, ms)| *ms).sum()
    }
}

/// The first line of a step's error.
fn error_line(error: &str) -> Option<&str> {
    error.lines().map(str::trim).find(|line| !line.is_empty())
}

impl FlowsView {
    /// The last runs, the newest first; the open one shows its steps.
    pub(super) fn render_runs(&self, ui: UiColors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(model) = self.model(cx) else {
            return Vec::new();
        };
        let (runs, flows) = {
            let model = model.read(cx);
            let runs: Vec<RunLogEntry> = model
                .recent_runs()
                .iter()
                .rev()
                .take(SHOWN_RUNS)
                .cloned()
                .collect();
            (runs, model.snapshot().flows.clone())
        };
        if runs.is_empty() {
            return vec![list_note(tr("No completed runs yet."), ui).into_any_element()];
        }
        let now = now_unix();
        runs.iter()
            .map(|run| {
                let flow = flows.iter().find(|flow| flow.id == run.flow_id);
                self.render_run(run, flow, now, ui, cx)
            })
            .collect()
    }

    fn render_run(
        &self,
        run: &RunLogEntry,
        flow: Option<&Flow>,
        now: u64,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let open = self.open_run.as_ref() == Some(&run.run_id);
        let io = self
            .model(cx)
            .and_then(|model| model.read(cx).run_io_for(&run.run_id));
        div()
            .mb(px(1.))
            .rounded(px(ui::RADIUS_SM))
            .when(open, |run| run.bg(ui.hover).pb(px(5.)))
            .child(self.run_row(run, flow, io.as_ref(), open, now, ui, cx))
            .when(open, |row| {
                row.children(self.run_steps(run, flow, io.as_ref(), ui, cx))
            })
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn run_row(
        &self,
        run: &RunLogEntry,
        flow: Option<&Flow>,
        io: Option<&RunIoSnapshot>,
        open: bool,
        now: u64,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let color = run_color(&run.status, ui);
        let mut title = if run.summary.is_empty() {
            run_status_label(&run.status).to_string()
        } else {
            localized_run_summary(&run.summary)
        };
        if io.is_some_and(|io| io.dry_run) {
            title = trf("Test · {0}", &[&title]);
        }
        let mut about = vec![
            flow.map_or_else(|| run.flow_id.0.clone(), |flow| flow.name.clone()),
            past_time_label(run.finished_at_unix, now),
            format_duration_ms(run_duration_ms(run)),
        ];
        if run.private {
            about.push(tr("Private").to_string());
        }
        let (flow_id, run_id) = (run.flow_id.clone(), run.run_id.clone());
        div()
            .id(SharedString::from(format!("pulse-run-{}", run.run_id.0)))
            .min_h(px(44.))
            .pl(px(5.))
            .pr(px(9.))
            .flex()
            .items_center()
            .gap(px(7.))
            .rounded(px(ui::RADIUS_SM))
            // The runs of a deleted flow have no canvas to show their path on.
            .when(flow.is_some(), |row| {
                row.cursor_pointer()
                    .when(!open, |row| row.hover(move |style| style.bg(ui.hover)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        // The panel of a failed step narrows the Pulse to tabs: the list stays.
                        this.pulse_tab = PulseTab::Runs;
                        this.highlight_run(flow_id.clone(), run_id.clone(), cx);
                    }))
            })
            .child(
                icon(
                    if open {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronRight
                    },
                    ui.text_muted,
                )
                .size(px(13.)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(11.5))
                            .text_color(ui.text_muted)
                            .child(about.join(" · ")),
                    ),
            )
            .children(self.run_chat_button(run, flow, ui, cx))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .text_size(px(theme::TEXT_SM))
                    .text_color(color)
                    .child(div().size(px(7.)).rounded_full().bg(color))
                    .child(run_status_label(&run.status)),
            )
    }

    /// «Chat ↗»: the conversation of the run's last agent step.
    fn run_chat_button(
        &self,
        run: &RunLogEntry,
        flow: Option<&Flow>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let is_agent = |id: &NodeId| {
            flow.is_some_and(|flow| {
                flow.nodes
                    .iter()
                    .any(|node| &node.id == id && matches!(node.kind, NodeKind::Agent(_)))
            })
        };
        let step = run.agent_steps_or_legacy(is_agent).pop()?;
        let flow_id = run.flow_id.clone();
        Some(
            ui::quiet_button(
                SharedString::from(format!("open-chat-{}", run.run_id.0)),
                tr("Chat ↗"),
                ui,
            )
            .flex_none()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.open_step_chat(&flow_id, step.clone(), window, cx);
            }))
            .into_any_element(),
        )
    }

    /// The steps of the open run, each a way to its data.
    fn run_steps(
        &self,
        run: &RunLogEntry,
        flow: Option<&Flow>,
        io: Option<&RunIoSnapshot>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let last = run.path.len().saturating_sub(1);
        run.path
            .iter()
            .enumerate()
            .filter_map(|(index, id)| {
                let node = flow?.nodes.iter().find(|node| &node.id == id)?;
                let step = io.and_then(|io| io.steps.iter().rev().find(|s| &s.node_id == id));
                let error = step
                    .and_then(|step| step.error.as_deref())
                    .and_then(error_line);
                let failed = error.is_some() || (index == last && run.status == RunStatus::Failed);
                let color = if failed {
                    ui.error
                } else if index == last {
                    run_color(&run.status, ui)
                } else {
                    ui.success
                };
                let result = match (error, step.and_then(|step| step.port_taken.as_deref())) {
                    (Some(error), _) => error.to_string(),
                    (None, Some(port)) => port_label_for_node(&node.kind, port),
                    (None, None) => String::new(),
                };
                let time = run
                    .step_durations_ms
                    .iter()
                    .find(|(step, _)| step == id)
                    .map(|(_, ms)| format_duration_ms(*ms))
                    .unwrap_or_default();
                let (flow_id, run_id, node_id) =
                    (run.flow_id.clone(), run.run_id.clone(), id.clone());
                Some(
                    step_row(index, color, node.title.clone(), result, failed, time, ui)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.show_run_step(
                                flow_id.clone(),
                                run_id.clone(),
                                node_id.clone(),
                                cx,
                            );
                        }))
                        .into_any_element(),
                )
            })
            .collect()
    }
}

fn step_row(
    index: usize,
    color: Hsla,
    title: String,
    result: String,
    failed: bool,
    time: String,
    ui: UiColors,
) -> Stateful<Div> {
    div()
        .id(("pulse-step", index))
        .h(px(27.))
        .ml(px(20.))
        .mr(px(5.))
        .px(px(7.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(px(ui::RADIUS_XS))
        .text_size(px(theme::TEXT_SM + 0.5))
        .cursor_pointer()
        .hover(move |style| style.bg(ui.pressed))
        .tooltip(ui::tooltip(tr("Show this step's data"), None))
        .child(div().flex_none().size(px(7.)).rounded_full().bg(color))
        .child(div().flex_1().min_w_0().truncate().child(title))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_size(px(11.5))
                .text_color(if failed { ui.error } else { ui.text_muted })
                .child(result),
        )
        .child(
            div()
                .flex_none()
                .min_w(px(44.))
                .text_right()
                .text_size(px(11.5))
                .text_color(ui.text_muted)
                .child(time),
        )
}
