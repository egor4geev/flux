use flux_flow::Condition;
use gpui::App;

use crate::flows::model::editor::build_leaf_condition;
use crate::flows::ui::editor::{ConditionCombinator, ConditionRuleEditor};

pub(in crate::flows::ui::editor) fn build_condition_from_editors(
    mode: &ConditionCombinator,
    rules: &[ConditionRuleEditor],
    cx: &App,
) -> Option<Condition> {
    match mode {
        ConditionCombinator::None => None,
        ConditionCombinator::CustomPreserved(cond) => Some(cond.clone()),
        ConditionCombinator::All | ConditionCombinator::Any => {
            let built: Vec<Condition> = rules
                .iter()
                .filter_map(|r| {
                    let field = r.field_input.read(cx).text();
                    let val = r.value_input.read(cx).text();
                    if field == r.initial_field
                        && r.op == r.initial_op
                        && val == r.initial_value
                        && let Some(orig) = &r.original
                    {
                        return Some(orig.clone());
                    }
                    build_leaf_condition(&field, r.op, &val)
                })
                .collect();
            match built.len() {
                0 => None,
                1 => built.into_iter().next(),
                _ => match mode {
                    ConditionCombinator::All => Some(Condition::All { conditions: built }),
                    ConditionCombinator::Any => Some(Condition::Any { conditions: built }),
                    _ => None,
                },
            }
        }
    }
}
