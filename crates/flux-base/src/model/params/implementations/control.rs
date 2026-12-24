use serde_json::Value;

use crate::model::params::implementations::values::same;
use crate::model::params::{Choice, Control};

impl Control {
    /// The values to choose from; none for a switch, a text, a number.
    pub fn choices(&self) -> &[Choice] {
        match self {
            Control::Segments(choices)
            | Control::Select(choices)
            | Control::Radio(choices)
            | Control::Stepper(choices)
            | Control::Own(choices) => choices,
            Control::Switch
            | Control::Text { .. }
            | Control::Number { .. }
            | Control::Area { .. }
            | Control::List { .. }
            | Control::Secret => &[],
        }
    }

    /// It takes the whole width, under the parameter's name.
    pub fn wide(&self) -> bool {
        matches!(
            self,
            Control::Radio(_) | Control::Area { .. } | Control::List { .. }
        )
    }

    /// Which of the choices is made; none — the value is not among them (an older file).
    pub fn chosen(&self, value: &Value) -> Option<usize> {
        self.choices()
            .iter()
            .position(|choice| same(&choice.value, value))
    }

    /// The choice after (`more`) or before the one made. A number that is not among the choices goes to
    /// the nearest one on that side.
    pub fn next_choice(&self, value: &Value, more: bool) -> Option<&Choice> {
        let choices = self.choices();
        if let Some(at) = self.chosen(value) {
            let next = if more {
                at.checked_add(1)
            } else {
                at.checked_sub(1)
            };
            return choices.get(next?);
        }
        let number = value.as_f64()?;
        let beyond = |choice: &&Choice| {
            choice.value.as_f64().is_some_and(
                |other| {
                    if more { other > number } else { other < number }
                },
            )
        };
        if more {
            choices.iter().find(beyond)
        } else {
            choices.iter().rev().find(beyond)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_step_goes_to_the_next_choice_even_from_a_value_between_them() {
        let steps = Control::Stepper(vec![
            Choice::new(0.8, "80 %"),
            Choice::new(1., "100 %"),
            Choice::new(1.25, "125 %"),
        ]);
        let label = |value: Value, more| {
            steps
                .next_choice(&value, more)
                .map(|choice| choice.label.to_string())
        };
        assert_eq!(label(json!(1), true).as_deref(), Some("125 %"));
        assert_eq!(label(json!(1.0), false).as_deref(), Some("80 %"));
        assert_eq!(label(json!(1.25), true), None);
        assert_eq!(label(json!(0.8), false), None);
        assert_eq!(label(json!(1.1), true).as_deref(), Some("125 %"));
        assert_eq!(label(json!(1.1), false).as_deref(), Some("100 %"));
        assert_eq!(label(Value::Null, true), None);
        assert_eq!(steps.chosen(&json!(1.1)), None);
    }
}
