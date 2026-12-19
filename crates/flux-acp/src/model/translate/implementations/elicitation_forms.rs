//! The questions of an `elicitation/create` form and the encoding of the answers.

use flux_agent::{Question, QuestionOption};
use serde_json::{Map, Value, json};

use crate::model::translate::ElicitationField;

// --- Elicitation form parsing & answer encoding ---

pub fn parse_elicitation_form(schema: &Value) -> (Vec<Question>, Vec<ElicitationField>) {
    let Some(props) = schema["properties"].as_object() else {
        return (Vec::new(), Vec::new());
    };

    // Sort primary question keys (`q1`, `q2`, ...) naturally by numeric suffix so multi-question
    // forms keep their declared order even though JSON object keys are ordered lexicographically.
    let mut keys: Vec<&String> = props
        .keys()
        .filter(|key| !key.ends_with("_other"))
        .collect();
    keys.sort_by_key(|key| {
        let num = key
            .strip_prefix('q')
            .and_then(|rest| rest.parse::<u32>().ok())
            .unwrap_or(u32::MAX);
        (num, key.as_str())
    });

    let mut questions = Vec::new();
    let mut fields = Vec::new();
    for key in keys {
        let prop = &props[key];
        let title = prop["title"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(key)
            .to_string();
        let other_key = format!("{key}_other");
        let has_other = props.contains_key(&other_key);

        let is_array = prop["type"].as_str() == Some("array");
        let raw_choices = if is_array {
            prop["items"]["anyOf"]
                .as_array()
                .or_else(|| prop["items"]["oneOf"].as_array())
        } else {
            prop["oneOf"]
                .as_array()
                .or_else(|| prop["anyOf"].as_array())
        };

        let mut options = Vec::new();
        let mut wire_options = Vec::new();
        for choice in raw_choices.into_iter().flatten() {
            let val = choice["const"]
                .as_str()
                .or_else(|| choice["title"].as_str())
                .unwrap_or_default()
                .to_string();
            let label = choice["title"].as_str().unwrap_or(&val).to_string();
            let description = choice["description"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            if !val.is_empty() || !label.is_empty() {
                wire_options.push((val.clone(), label.clone()));
                options.push(QuestionOption {
                    value: val,
                    label,
                    description,
                    preview: None,
                });
            }
        }

        // Fallback for simple `enum` arrays.
        if options.is_empty()
            && let Some(enums) = prop["enum"].as_array()
        {
            for item in enums {
                if let Some(val) = item.as_str() {
                    wire_options.push((val.to_string(), val.to_string()));
                    options.push(QuestionOption {
                        value: val.to_string(),
                        label: val.to_string(),
                        description: String::new(),
                        preview: None,
                    });
                }
            }
        }

        questions.push(Question {
            question: title.clone(),
            header: String::new(),
            options,
            multi_select: is_array,
        });
        fields.push(ElicitationField {
            key: key.clone(),
            other_key: has_other.then_some(other_key),
            title,
            multi_select: is_array,
            options: wire_options,
        });
    }

    (questions, fields)
}

pub(in crate::model::translate) fn encode_elicitation_answers(
    fields: &[ElicitationField],
    answers: &[(String, String)],
) -> Value {
    let mut map = Map::new();
    for (idx, field) in fields.iter().enumerate() {
        let answer_text = answers
            .iter()
            .find(|(q, _)| q == &field.title)
            .or_else(|| answers.get(idx))
            .map(|(_, a)| a.trim())
            .unwrap_or_default();
        if answer_text.is_empty() {
            continue;
        }
        if field.multi_select {
            let mut selected_consts = Vec::new();
            let mut unmatched = Vec::new();
            for part in split_multi_answer(answer_text, &field.options) {
                if let Some((wire, _)) = find_option(&field.options, &part) {
                    if !selected_consts.contains(&wire) {
                        selected_consts.push(wire);
                    }
                } else if !part.is_empty() {
                    unmatched.push(part);
                }
            }
            if !selected_consts.is_empty() {
                map.insert(field.key.clone(), json!(selected_consts));
            }
            if !unmatched.is_empty()
                && let Some(other_key) = &field.other_key
            {
                map.insert(other_key.clone(), json!(unmatched.join(", ")));
            }
        } else if let Some((wire, _)) = find_option(&field.options, answer_text) {
            map.insert(field.key.clone(), json!(wire));
        } else if let Some(other_key) = &field.other_key {
            map.insert(other_key.clone(), json!(answer_text));
        } else {
            map.insert(field.key.clone(), json!(answer_text));
        }
    }
    Value::Object(map)
}

fn find_option(options: &[(String, String)], text: &str) -> Option<(String, String)> {
    options
        .iter()
        .find(|(wire, label)| label == text || wire == text)
        .cloned()
}

/// Splits a comma-joined multi-select answer (`"Cheese, Olives, Extra mushrooms"`) while keeping
/// option labels that themselves contain commas intact.
fn split_multi_answer(text: &str, options: &[(String, String)]) -> Vec<String> {
    let mut remaining = text.trim();
    let mut parts = Vec::new();
    while !remaining.is_empty() {
        // Prefer matching a known option label at the start of `remaining`.
        let matched = options
            .iter()
            .filter_map(|(_, label)| {
                let after = remaining.strip_prefix(label.as_str())?;
                if after.is_empty() || after.starts_with(", ") {
                    Some((
                        label.len(),
                        label.as_str(),
                        after.strip_prefix(", ").unwrap_or(""),
                    ))
                } else {
                    None
                }
            })
            .max_by_key(|(len, _, _)| *len);
        if let Some((_, label, rest)) = matched {
            parts.push(label.to_string());
            remaining = rest.trim_start();
            continue;
        }
        match remaining.split_once(", ") {
            Some((head, rest)) => {
                parts.push(head.trim().to_string());
                remaining = rest.trim_start();
            }
            None => {
                parts.push(remaining.to_string());
                break;
            }
        }
    }
    parts
}
