use std::time::Duration;

use gpui::prelude::*;
use gpui::{AnyElement, Context, div, px};

use crate::ui::editor::{CanvasNotice, FlowsView};
use crate::view::geometry::ConnectReject;
use flux_base::i18n::tr;
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, UiColors};
use flux_base::{components as ui, motion};

impl FlowsView {
    pub(in crate::ui) fn show_notice(
        &mut self,
        text: impl Into<String>,
        is_error: bool,
        cx: &mut Context<Self>,
    ) {
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(2600))
                .await;
            let _ = this.update(cx, |this, cx| {
                this.canvas_notice = None;
                cx.notify();
            });
        });
        self.canvas_notice = Some(CanvasNotice {
            text: text.into(),
            is_error,
            _clear_task: task,
        });
        cx.notify();
    }

    pub(in crate::ui) fn show_connect_reject_notice(
        &mut self,
        reason: ConnectReject,
        cx: &mut Context<Self>,
    ) {
        let msg = match reason {
            ConnectReject::CycleDetected | ConnectReject::SelfLoop => {
                tr("Cannot create a cycle in the workflow")
            }
            ConnectReject::TargetIsTrigger => tr("Triggers cannot have incoming connections"),
            ConnectReject::DuplicateEdge => tr("These blocks are already connected"),
            ConnectReject::MissingNode => tr("Target block no longer exists"),
        };
        self.show_notice(msg, true, cx);
    }

    /// What just happened or can't be done, for a moment over the canvas.
    pub(in crate::ui) fn render_canvas_notice(&self, ui: UiColors) -> Option<AnyElement> {
        let notice = self.canvas_notice.as_ref()?;
        let (glyph, color) = if notice.is_error {
            (IconName::Warning, ui.error)
        } else {
            (IconName::Check, ui.success)
        };
        Some(
            motion::inert(
                div().flex().justify_center().child(
                    ui::popover(ui)
                        .px(px(12.))
                        .py(px(7.))
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .text_size(px(theme::TEXT_SM + 0.5))
                        .child(icon(glyph, color).size(px(14.)).flex_none())
                        .child(notice.text.clone()),
                ),
            )
            .into_any_element(),
        )
    }
}
