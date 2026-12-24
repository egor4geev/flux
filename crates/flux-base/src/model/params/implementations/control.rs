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
}
