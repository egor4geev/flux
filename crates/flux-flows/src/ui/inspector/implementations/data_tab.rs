use flux_flow::{Flow, Node, NodeKind, StepIoRecord};
use gpui::prelude::*;
use gpui::{App, ClipboardItem, Context, Div, FontWeight, div, px};

use crate::errors::localized_error;
use crate::model::summary::{now_unix, past_time_label};
use crate::service::LiveNodeState;
use crate::summary::localized_run_summary;
use crate::ui::editor::{FlowsView, ResolvedTrace, format_duration_ms, port_label_for_node};
use crate::ui::inspector::{
    extract_template_vars, insp_hint, insp_section, insp_vars, json_box, truncate_json_display,
};
use flux_base::components::{self as ui, NoticeKind};
use flux_base::i18n::tr;
use flux_base::theme::{self, UiColors};

/// What a step got or gave, as text to read.
fn shown_json(value: &serde_json::Value) -> String {
    truncate_json_display(
        &serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string()),
    )
}

impl FlowsView {
    /// The «Data» tab: what the block got and gave in the run shown on the canvas.
    pub(super) fn render_node_data_tab(
        &self,
        flow: &Flow,
        node: &Node,
        trace: Option<&ResolvedTrace>,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let step = self.step_io_for_node(flow, node, trace, cx);
        let failed = trace
            .and_then(|trace| trace.nodes.get(&node.id))
            .is_some_and(|badge| badge.state == LiveNodeState::Failed);
        let kept = || insp_hint(tr("Full error text is only kept until Flux quits."), ui);
        let body = div().flex().flex_col().gap(px(10.)).pt(px(4.)).when_some(
            trace.and_then(|trace| self.shown_run_label(trace, cx)),
            |body, run| body.child(insp_hint(run, ui)),
        );
        if self.run_is_private(flow, trace, cx) {
            let error = step.as_ref().and_then(|step| step.error.as_deref());
            return body
                .children(error.map(|error| self.step_error(error, ui, cx)))
                .when(error.is_none() && failed, |body| body.child(kept()))
                .child(insp_hint(
                    tr("This run is private — its data isn't shown."),
                    ui,
                ));
        }
        match step {
            Some(step) => self.step_data(body, node, &step, ui, cx),
            None if failed => {
                let summary = trace.and_then(|trace| self.shown_run_summary(trace, cx));
                body.children(summary.map(|summary| self.step_error(&summary, ui, cx)))
                    .child(kept())
            }
            None if trace.is_some() => {
                body.child(insp_hint(tr("The step didn't run this time."), ui))
            }
            None => body
                .child(insp_hint(
                    tr(
                        "Run a Dry Run or select a recent run in Pulse to inspect step input and output.",
                    ),
                    ui,
                ))
                .child(
                    div().flex().child(
                        ui::text_button("insp-data-dry-run", tr("Run test"), false, ui)
                            .on_click(cx.listener(|this, _, _, cx| this.trigger_dry_run(cx))),
                    ),
                ),
        }
    }

    fn step_data(
        &self,
        body: Div,
        node: &Node,
        step: &StepIoRecord,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let is_agent = matches!(node.kind, NodeKind::Agent(_));
        let prefix = if matches!(node.kind, NodeKind::Trigger(_)) {
            "trigger"
        } else {
            "last"
        };
        let vars = extract_template_vars(prefix, &step.output);
        let mut result = vec![format_duration_ms(step.duration_ms)];
        result.extend(
            step.port_taken
                .as_deref()
                .map(|port| port_label_for_node(&node.kind, port)),
        );
        body.child(
            div()
                .text_size(px(theme::TEXT_SM + 0.5))
                .text_color(if step.error.is_some() {
                    ui.error
                } else {
                    ui.success
                })
                .child(result.join(" · ")),
        )
        .children(
            step.error
                .as_deref()
                .map(|error| self.step_error(error, ui, cx)),
        )
        .child(
            insp_section(tr("Input (the last run)"), ui)
                .child(json_box(&shown_json(&step.input), ui)),
        )
        .child(
            insp_section(tr("Output → on along the wire"), ui)
                .child(json_box(&shown_json(&step.output), ui)),
        )
        .when(!vars.is_empty(), |body| {
            let hint = if is_agent {
                tr("Click to insert into prompt or copy")
            } else {
                tr("Click to copy.")
            };
            body.child(
                insp_section(tr("Variables"), ui)
                    .child(insp_vars(
                        "io-var-chip",
                        vars,
                        hint,
                        ui,
                        cx,
                        move |this, var, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(var.to_string()));
                            // Only an agent's block has the prompt: elsewhere the hidden one stays as
                            // it is, and with it the flow's autonomy.
                            if is_agent {
                                this.prompt_input
                                    .update(cx, |input, cx| input.insert(var, cx));
                            }
                        },
                    ))
                    .child(insp_hint(hint, ui)),
            )
        })
    }

    /// A step's error, whole, with a way to copy it.
    fn step_error(&self, error: &str, ui: UiColors, cx: &mut Context<Self>) -> Div {
        // Copied as the engine wrote it: that is what the logs hold.
        let copied = error.to_string();
        let notice = ui::notice_with(
            NoticeKind::Error,
            div()
                .flex()
                .flex_col()
                .gap(px(5.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr("Error"))
                        .child(
                            ui::quiet_button("insp-copy-step-error", tr("Copy"), ui).on_click(
                                cx.listener(move |_, _, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        copied.clone(),
                                    ));
                                }),
                            ),
                        ),
                )
                .child(
                    div()
                        .text_size(px(theme::TEXT_SM))
                        .child(localized_error(error)),
                ),
            ui,
        );
        // A short error does not shrink the card: it takes the panel's width.
        div().flex().child(notice.flex_1().min_w_0())
    }

    /// Which run the data is of: what came of it and when.
    fn shown_run_label(&self, trace: &ResolvedTrace, cx: &App) -> Option<String> {
        if trace.is_dry_run {
            return Some(tr("Test run").to_string());
        }
        let model = self.model(cx)?;
        let model = model.read(cx);
        let run = model
            .recent_runs()
            .iter()
            .find(|run| Some(&run.run_id) == trace.run_id.as_ref())?;
        Some(format!(
            "{} · {}",
            localized_run_summary(&run.summary),
            past_time_label(run.finished_at_unix, now_unix())
        ))
    }

    fn shown_run_summary(&self, trace: &ResolvedTrace, cx: &App) -> Option<String> {
        let model = self.model(cx)?;
        let model = model.read(cx);
        model
            .recent_runs()
            .iter()
            .find(|run| Some(&run.run_id) == trace.run_id.as_ref())
            .map(|run| localized_run_summary(&run.summary))
            .filter(|summary| !summary.is_empty())
    }

    /// The inspected run is private (plugin API 0.9): a private flow's, or a run Flux recorded as
    /// private — its steps keep no data to show.
    fn run_is_private(&self, flow: &Flow, trace: Option<&ResolvedTrace>, cx: &App) -> bool {
        if flow.private {
            return true;
        }
        let Some(model) = self.model(cx) else {
            return false;
        };
        let m = model.read(cx);
        trace.and_then(|t| t.run_id.as_ref()).is_some_and(|run_id| {
            m.run_io_for(run_id).is_some_and(|io| io.private)
                || m.recent_runs()
                    .iter()
                    .any(|r| &r.run_id == run_id && r.private)
        })
    }

    fn step_io_for_node(
        &self,
        flow: &Flow,
        node: &Node,
        trace: Option<&ResolvedTrace>,
        cx: &App,
    ) -> Option<StepIoRecord> {
        let model = self.model(cx)?;
        let m = model.read(cx);
        if let Some(t) = trace {
            if let Some(run_id) = t.run_id.as_ref() {
                if let Some(io) = m.run_io_for(run_id)
                    && let Some(step) = io.steps.iter().rev().find(|s| s.node_id == node.id)
                {
                    return Some(step.clone());
                }
                if t.is_dry_run
                    && let Some(report) = m.last_dry_run(&flow.id)
                    && &report.run_id == run_id
                    && let Some(step) = report.steps.iter().rev().find(|s| s.node_id == node.id)
                {
                    return Some(step.clone());
                }
            }
            // Never silently substitute an unrelated Dry Run when inspecting a specific real run.
            return None;
        }
        if let Some(report) = m.last_dry_run(&flow.id)
            && let Some(step) = report.steps.iter().rev().find(|s| s.node_id == node.id)
        {
            return Some(step.clone());
        }
        None
    }
}
