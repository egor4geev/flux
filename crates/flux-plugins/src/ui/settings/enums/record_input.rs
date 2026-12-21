use crate::ui::settings::{Lines, Row};

/// The input of a record's field.
pub(in crate::ui::settings) enum RecordInput {
    Line(Row),
    Lines(Lines),
    Switch(bool),
    /// The chosen option's value.
    Choice(String),
}
