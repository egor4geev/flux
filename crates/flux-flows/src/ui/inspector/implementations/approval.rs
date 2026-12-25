use flux_flow::{ApprovalMode, Flow};
use gpui::prelude::*;
use gpui::{ClipboardItem, Context, Div, div, px};

use crate::ui::editor::FlowsView;
use crate::ui::inspector::{
    chip_button, flow_template_vars, insp_field, insp_hint, insp_section, insp_toggle, insp_vars,
};
use flux_base::components::{self as ui, NoticeKind};
use flux_base::i18n::tr;
use flux_base::theme::UiColors;

impl FlowsView {
    /// The card a draft waits on: its title, where it goes, the text.
    pub(super) fn render_approval_fields_section(
        &self,
        flow: &Flow,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        insp_section(tr("Card"), ui)
            .child(insp_field(
                tr("Card title"),
                self.approval_title_input.clone(),
                ui,
            ))
            .child(insp_field(
                tr("Channel"),
                self.approval_channel_input.clone(),
                ui,
            ))
            .child(insp_field(
                tr("Target"),
                self.approval_target_input.clone(),
                ui,
            ))
            .child(insp_field(
                tr("Draft"),
                self.approval_body_input.clone(),
                ui,
            ))
            .child(insp_toggle(
                "insp-allow-edit",
                tr("Allow editing draft before sending"),
                None,
                self.form_allow_edit,
                ui,
                cx,
                |this, on| this.form_allow_edit = on,
            ))
            .child(insp_vars(
                "appr-var",
                flow_template_vars(flow).iter().map(|var| var.to_string()),
                tr("Copy variable"),
                ui,
                cx,
                |_, var, cx| cx.write_to_clipboard(ClipboardItem::new_string(var.to_string())),
            ))
    }

    /// «With approval | Full autonomy», for the whole flow: autonomy only after a question, and
    /// any edit of the prompt, the trigger or the target takes it back.
    pub(super) fn render_approval_trust_section(
        &self,
        private: bool,
        autonomy_valid: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let asks = self.form_approval_mode == ApprovalMode::RequireApproval || !autonomy_valid;
        let hint = if !asks {
            tr("Replies go directly to the triggering chat or task without a confirmation card.")
        } else if private {
            tr(
                "Hidden-chat drafts appear only inside that hidden chat in FluxGram after entering your passphrase. Pulse and the remote bot show only a masked reminder.",
            )
        } else {
            tr("Drafts pause in the Pulse and remote bot until you click Send or Reject.")
        };
        insp_section(tr("Approval and action"), ui)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(5.))
                    .child(
                        chip_button("insp-with-approval", tr("With approval"), asks, ui).when(
                            !asks,
                            |chip| {
                                chip.on_click(
                                    cx.listener(|this, _, _, cx| this.revoke_full_autonomy_now(cx)),
                                )
                            },
                        ),
                    )
                    .child(
                        chip_button("insp-full-autonomy", tr("Full autonomy"), !asks, ui).when(
                            asks,
                            |chip| {
                                chip.on_click(cx.listener(|this, _, window, cx| {
                                    this.request_full_autonomy(window, cx)
                                }))
                            },
                        ),
                    ),
            )
            .child(insp_hint(hint, ui))
            .child(insp_hint(
                tr("Applies to all approval and send blocks in this flow."),
                ui,
            ))
            .when(asks && self.autonomy_revoked_notice, |section| {
                section.child(ui::notice(
                    NoticeKind::Warning,
                    tr("Autonomy was reset after an edit: drafts wait for your approval again."),
                    ui,
                ))
            })
    }
}
