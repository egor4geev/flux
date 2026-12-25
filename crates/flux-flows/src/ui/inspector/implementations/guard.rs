use flux_flow::Flow;
use gpui::prelude::*;
use gpui::{Context, Div, div, px};

use crate::ui::editor::{
    ConditionCombinator, ConditionOpChoice, FlowsView, has_invalid_quiet_hours,
};
use crate::ui::inspector::{
    chip_button, flow_field_hints, insp_field, insp_hint, insp_options, insp_pair, insp_section,
    insp_vars,
};
use flux_base::components::{self as ui, NoticeKind};
use flux_base::i18n::tr;
use flux_base::icons::IconName;
use flux_base::theme::UiColors;

/// The most rules a condition is edited with.
const MAX_RULES: usize = 6;

impl FlowsView {
    pub(super) fn render_guard_inspector(
        &self,
        flow: &Flow,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .child(insp_section(tr("Frequency"), ui).child(insp_pair(
                insp_field(tr("Cooldown (sec)"), self.cooldown_input.clone(), ui),
                insp_field(tr("Max consecutive replies"), self.streak_input.clone(), ui),
            )))
            .child(self.quiet_hours_section(ui, cx))
            .child(
                insp_section(tr("Chats and tasks"), ui)
                    .child(insp_field(
                        tr("Only these chats or tasks (optional)"),
                        self.allow_targets_input.clone(),
                        ui,
                    ))
                    .child(insp_field(
                        tr("Exclude chats or tasks (optional)"),
                        self.deny_targets_input.clone(),
                        ui,
                    )),
            )
            .child(self.condition_section(flow, ui, cx))
    }

    fn quiet_hours_section(&self, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let (from, to) = (
            self.quiet_start_input.read(cx).text(),
            self.quiet_end_input.read(cx).text(),
        );
        let presets = [
            (
                ("23:00", "09:00"),
                "23:00–09:00".to_string(),
                from == "23:00" && to == "09:00",
            ),
            (("", ""), tr("Clear").to_string(), false),
        ];
        insp_section(tr("Quiet hours"), ui)
            .child(insp_pair(
                insp_field(tr("Quiet hours from"), self.quiet_start_input.clone(), ui),
                insp_field(tr("to"), self.quiet_end_input.clone(), ui),
            ))
            .child(insp_options(
                "quiet-preset",
                None,
                presets,
                ui,
                cx,
                |this, hours, cx| {
                    // One edit, not one per field.
                    this.loading_form = true;
                    this.quiet_start_input
                        .update(cx, |input, cx| input.set_text(hours.0, cx));
                    this.quiet_end_input
                        .update(cx, |input, cx| input.set_text(hours.1, cx));
                    this.loading_form = false;
                },
            ))
            .when(has_invalid_quiet_hours(&from, &to), |section| {
                section.child(ui::notice(
                    NoticeKind::Warning,
                    tr("Use HH:MM format for both times (e.g. 23:00 and 08:00)"),
                    ui,
                ))
            })
    }

    fn condition_section(&self, flow: &Flow, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let mode = &self.cond_mode;
        let kinds = [
            (
                tr("No condition"),
                matches!(mode, ConditionCombinator::None),
            ),
            (
                tr("Match all (AND)"),
                matches!(mode, ConditionCombinator::All),
            ),
            (
                tr("Match any (OR)"),
                matches!(mode, ConditionCombinator::Any),
            ),
        ];
        let chips: Vec<_> = kinds
            .into_iter()
            .enumerate()
            .map(|(index, (name, active))| {
                chip_button(("cond-mode", index), name, active, ui).on_click(cx.listener(
                    move |this, _, _, cx| {
                        let mode = match index {
                            0 => ConditionCombinator::None,
                            1 => ConditionCombinator::All,
                            _ => ConditionCombinator::Any,
                        };
                        this.set_condition_combinator(mode, cx);
                    },
                ))
            })
            .collect();
        let section = insp_section(tr("Condition"), ui)
            .child(div().flex().flex_wrap().gap(px(5.)).children(chips));
        match mode {
            ConditionCombinator::None => section,
            ConditionCombinator::CustomPreserved(_) => section.child(insp_hint(
                tr(
                    "Custom nested condition preserved. Switch to AND/OR or Off above to replace it.",
                ),
                ui,
            )),
            ConditionCombinator::All | ConditionCombinator::Any => section
                .children((0..self.cond_rules.len()).map(|index| self.rule_card(index, ui, cx)).collect::<Vec<_>>())
                .child(insp_vars(
                    "cond-field-hint",
                    flow_field_hints(flow).iter().map(|field| field.to_string()),
                    tr("Put this field into the last rule"),
                    ui,
                    cx,
                    |this, field, cx| {
                        if let Some(rule) = this.cond_rules.last() {
                            rule.field_input
                                .clone()
                                .update(cx, |input, cx| input.set_text(field, cx));
                        }
                    },
                ))
                .when(self.cond_rules.len() < MAX_RULES, |section| {
                    section.child(
                        div().flex().child(
                            ui::text_button("cond-add-rule", tr("Add rule"), false, ui).on_click(
                                cx.listener(|this, _, _, cx| this.add_condition_rule(cx)),
                            ),
                        ),
                    )
                }),
        }
    }

    /// One rule: the field, how it is compared and with what.
    fn rule_card(&self, index: usize, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let rule = &self.cond_rules[index];
        let operators = ConditionOpChoice::ALL
            .iter()
            .map(|&op| (op, op.label().to_string(), rule.op == op))
            .collect::<Vec<_>>();
        div()
            .p(px(9.))
            .rounded(px(ui::RADIUS_SM))
            .border_1()
            .border_color(ui.input_border)
            .flex()
            .flex_col()
            .gap(px(7.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(rule.field_input.clone()),
                    )
                    .child(
                        ui::icon_button(("cond-del-rule", index), IconName::Close, ui)
                            .tooltip(ui::tooltip(tr("Remove rule"), None))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.remove_condition_rule(index, cx)
                            })),
                    ),
            )
            .child(insp_rule_operators(index, operators, ui, cx))
            .when(rule.op != ConditionOpChoice::Exists, |card| {
                card.child(rule.value_input.clone())
            })
    }
}

fn insp_rule_operators(
    index: usize,
    operators: Vec<(ConditionOpChoice, String, bool)>,
    ui: UiColors,
    cx: &mut Context<FlowsView>,
) -> gpui::Stateful<Div> {
    // The rules' rows of operators are told apart by the element around them.
    div().id(("cond-rule-operators", index)).child(insp_options(
        "cond-op",
        None,
        operators,
        ui,
        cx,
        move |this, op, _| {
            if let Some(rule) = this.cond_rules.get_mut(index) {
                rule.op = *op;
            }
        },
    ))
}
