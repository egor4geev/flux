use flux_flow::Condition;
use gpui::App;
use serde_json::Value;

use crate::flows::ui::editor::{
    ConditionCombinator, ConditionOpChoice, ConditionRuleEditor, split_csv,
};

fn parse_scalar_condition_value(raw: &str) -> Value {
    let trimmed = raw.trim();
    if trimmed.eq_ignore_ascii_case("true") {
        return Value::Bool(true);
    }
    if trimmed.eq_ignore_ascii_case("false") {
        return Value::Bool(false);
    }
    if let Ok(i) = trimmed.parse::<i64>() {
        return Value::from(i);
    }
    Value::String(trimmed.to_string())
}

fn format_condition_value(val: &Value) -> String {
    match val {
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        other => other.to_string(),
    }
}

pub(in crate::flows::ui::editor) fn parse_single_leaf_condition(
    cond: &Condition,
) -> Option<(String, ConditionOpChoice, String)> {
    match cond {
        Condition::Contains { field, substring } => Some((
            field.clone(),
            ConditionOpChoice::Contains,
            substring.clone(),
        )),
        Condition::Equals { field, value } => Some((
            field.clone(),
            ConditionOpChoice::Equals,
            format_condition_value(value),
        )),
        Condition::NotEquals { field, value } => Some((
            field.clone(),
            ConditionOpChoice::NotEquals,
            format_condition_value(value),
        )),
        Condition::In { field, values } => {
            let formatted: Vec<String> = values.iter().map(format_condition_value).collect();
            // Values containing commas cannot round-trip losslessly through CSV editing.
            if formatted.iter().any(|s| s.contains(',')) {
                return None;
            }
            Some((field.clone(), ConditionOpChoice::In, formatted.join(", ")))
        }
        Condition::Exists { field } => {
            Some((field.clone(), ConditionOpChoice::Exists, String::new()))
        }
        _ => None,
    }
}

pub(in crate::flows::ui::editor) fn parse_leaf_conditions(
    conditions: &[Condition],
) -> Option<Vec<(String, ConditionOpChoice, String)>> {
    let mut out = Vec::with_capacity(conditions.len());
    for c in conditions {
        out.push(parse_single_leaf_condition(c)?);
    }
    Some(out)
}

fn build_leaf_condition(field: &str, op: ConditionOpChoice, raw_value: &str) -> Option<Condition> {
    let field = field.trim().to_string();
    if field.is_empty() {
        return None;
    }
    match op {
        ConditionOpChoice::Contains => Some(Condition::Contains {
            field,
            substring: raw_value.trim().to_string(),
        }),
        ConditionOpChoice::Equals => Some(Condition::Equals {
            field,
            value: parse_scalar_condition_value(raw_value),
        }),
        ConditionOpChoice::NotEquals => Some(Condition::NotEquals {
            field,
            value: parse_scalar_condition_value(raw_value),
        }),
        ConditionOpChoice::In => {
            let values: Vec<Value> = split_csv(raw_value)
                .into_iter()
                .map(|s| parse_scalar_condition_value(&s))
                .collect();
            Some(Condition::In { field, values })
        }
        ConditionOpChoice::Exists => Some(Condition::Exists { field }),
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn condition_leaf_round_trips_and_coerces_scalars() {
        let eq = build_leaf_condition("trigger.is_dm", ConditionOpChoice::Equals, "true").unwrap();
        assert_eq!(
            eq,
            Condition::Equals {
                field: "trigger.is_dm".into(),
                value: Value::Bool(true),
            }
        );
        let parsed = parse_single_leaf_condition(&eq).unwrap();
        assert_eq!(parsed.0, "trigger.is_dm");
        assert_eq!(parsed.1, ConditionOpChoice::Equals);
        assert_eq!(parsed.2, "true");

        let in_list =
            build_leaf_condition("trigger.queue", ConditionOpChoice::In, "FLUX, BE").unwrap();
        assert_eq!(
            in_list,
            Condition::In {
                field: "trigger.queue".into(),
                values: vec![Value::String("FLUX".into()), Value::String("BE".into())],
            }
        );
    }

    #[test]
    fn condition_in_with_commas_falls_back_to_custom_preserved() {
        let cond = Condition::In {
            field: "trigger.title".into(),
            values: vec![Value::String("a, b".into()), Value::String("c".into())],
        };
        assert!(parse_single_leaf_condition(&cond).is_none());
    }
}
