use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::theme::{self, UiColors};
use gpui::prelude::*;
use gpui::{AnyElement, MouseButton, SharedString, div, px};

use crate::ui::panel::{
    BoardCommand, BoardCommandCallback, BoardRenderContext, CloseConfirm, CloseConfirmReason,
};

/// Inline confirmation bar directly under the board tabs before closing a board with active state.
pub(in crate::ui::panel) fn render_close_confirm(
    confirm: &CloseConfirm,
    ctx: &BoardRenderContext,
    on_cmd: &BoardCommandCallback,
) -> AnyElement {
    let ui = ctx.ui;
    let message = match confirm.reason {
        CloseConfirmReason::PendingQuestion => trf(
            "Close “{0}”? The agent’s pending question will be cancelled.",
            &[&confirm.title],
        ),
        CloseConfirmReason::PendingNetwork => trf(
            "Close “{0}”? Its pending network request will be declined.",
            &[&confirm.title],
        ),
        CloseConfirmReason::StagedNotes => trf(
            "Close “{0}”? Its unsent board notes will be discarded.",
            &[&confirm.title],
        ),
    };
    let on_cancel = on_cmd.clone();
    let on_confirm = on_cmd.clone();
    div()
        .id(SharedString::from(format!(
            "{}-board-close-confirm",
            ctx.scope
        )))
        .flex_none()
        .w_full()
        .min_w_0()
        .px(px(12.))
        .py(px(8.))
        .bg(ui.elevated.blend(UiColors::tint(ui.warning, 0.08)))
        .border_b_1()
        .border_color(UiColors::tint(ui.warning, 0.35))
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            div()
                .flex_1()
                .min_w(px(160.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    icon(IconName::Warning, ui.warning)
                        .size(px(14.))
                        .flex_none(),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.foreground)
                        .child(message),
                ),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    ui::text_button(
                        SharedString::from(format!("{}-board-close-cancel", ctx.scope)),
                        tr("Cancel"),
                        false,
                        ui,
                    )
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        on_cancel(BoardCommand::CancelRemove, window, cx);
                    }),
                )
                .child(
                    ui::danger_button(
                        SharedString::from(format!("{}-board-close-yes", ctx.scope)),
                        tr("Close"),
                        true,
                        ui,
                    )
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        on_confirm(BoardCommand::ConfirmRemove, window, cx);
                    }),
                ),
        )
        .into_any_element()
}
