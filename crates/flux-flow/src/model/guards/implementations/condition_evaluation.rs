//! Declarative field predicates (`Condition`) evaluated against run variables.

use serde_json::Value;

use crate::model::Condition;
use crate::template::lookup_path;

/// Evaluates a declarative [`Condition`] tree against `variables`.
pub fn evaluate_condition(condition: &Condition, variables: &Value) -> bool {
    match condition {
        Condition::Equals { field, value } => lookup_path(variables, field) == Some(value),
        Condition::NotEquals { field, value } => lookup_path(variables, field) != Some(value),
        Condition::Contains { field, substring } => lookup_path(variables, field)
            .and_then(Value::as_str)
            .is_some_and(|s| s.to_lowercase().contains(&substring.to_lowercase())),
        Condition::In { field, values } => {
            lookup_path(variables, field).is_some_and(|actual| values.contains(actual))
        }
        Condition::Exists { field } => lookup_path(variables, field).is_some_and(|v| !v.is_null()),
        Condition::All { conditions } => {
            conditions.iter().all(|c| evaluate_condition(c, variables))
        }
        Condition::Any { conditions } => {
            conditions.iter().any(|c| evaluate_condition(c, variables))
        }
        Condition::Not { condition } => !evaluate_condition(condition, variables),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn conditions_support_nested_boolean_logic() {
        let vars = json!({
            "trigger": {
                "queue": "FLUX",
                "is_dm": false,
                "text": "Hey @me please check the build"
            }
        });
        let cond = Condition::All {
            conditions: vec![
                Condition::In {
                    field: "trigger.queue".into(),
                    values: vec![json!("FLUX"), json!("BE")],
                },
                Condition::Contains {
                    field: "trigger.text".into(),
                    substring: "BUILD".into(),
                },
                Condition::Not {
                    condition: Box::new(Condition::Equals {
                        field: "trigger.is_dm".into(),
                        value: json!(true),
                    }),
                },
            ],
        };
        assert!(evaluate_condition(&cond, &vars));
    }
}
