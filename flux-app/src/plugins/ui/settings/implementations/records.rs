use flux_plugin::manifest::{RecordField, RecordFieldKind};
use gpui::{App, FocusHandle, Focusable};
use serde_json::Value;

use crate::plugins::ui::settings::{RecordCard, RecordInput};

/// A `records` setting's value as its cards hold it: a list of objects by the fields' keys.
pub(in crate::plugins::ui::settings) fn records_value(
    fields: &[RecordField],
    cards: &[RecordCard],
    cx: &App,
) -> Value {
    Value::Array(
        cards
            .iter()
            .map(|card| {
                Value::Object(
                    fields
                        .iter()
                        .zip(&card.inputs)
                        .map(|(field, input)| (field.key.clone(), input_value(input, cx)))
                        .collect(),
                )
            })
            .collect(),
    )
}

fn input_value(input: &RecordInput, cx: &App) -> Value {
    match input {
        RecordInput::Line(row) => Value::String(row.input.read(cx).text()),
        RecordInput::Lines(lines) => Value::String(lines.input.read(cx).text()),
        RecordInput::Switch(on) => Value::Bool(*on),
        RecordInput::Choice(value) => Value::String(value.clone()),
    }
}

/// The keyboard's place in a record's field: its text fields have one.
pub(in crate::plugins::ui::settings) fn input_focus(
    input: &RecordInput,
    cx: &App,
) -> Option<FocusHandle> {
    match input {
        RecordInput::Line(row) => Some(row.input.focus_handle(cx)),
        RecordInput::Lines(lines) => Some(lines.input.focus_handle(cx)),
        RecordInput::Switch(_) | RecordInput::Choice(_) => None,
    }
}

/// A record's name: its first line field's text; none while it is empty.
pub(in crate::plugins::ui::settings) fn record_name(
    fields: &[RecordField],
    card: &RecordCard,
    cx: &App,
) -> Option<String> {
    fields
        .iter()
        .zip(&card.inputs)
        .find(|(field, _)| field.kind == RecordFieldKind::String)
        .and_then(|(_, input)| record_title(&input_value(input, cx)))
}

/// A name from a field's value: its first line, trimmed; none when empty.
fn record_title(value: &Value) -> Option<String> {
    let line = value.as_str()?.lines().next()?.trim();
    (!line.is_empty()).then(|| line.to_string())
}

/// Nothing is typed in the record: its text fields are empty (switches and choices don't count).
pub(in crate::plugins::ui::settings) fn record_is_empty(card: &RecordCard, cx: &App) -> bool {
    card.inputs.iter().all(|input| match input {
        RecordInput::Line(row) => row.input.read(cx).is_empty(),
        RecordInput::Lines(lines) => lines.input.read(cx).is_empty(),
        RecordInput::Switch(_) | RecordInput::Choice(_) => true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_is_named_by_the_first_line_of_its_text() {
        assert_eq!(
            record_title(&Value::String("  Take to Work \nmore".into())),
            Some("Take to Work".to_string())
        );
        assert_eq!(record_title(&Value::String("   ".into())), None);
        assert_eq!(record_title(&Value::String(String::new())), None);
        assert_eq!(record_title(&Value::Bool(true)), None);
    }
}
