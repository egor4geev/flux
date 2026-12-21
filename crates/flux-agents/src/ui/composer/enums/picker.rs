/// The pickers under the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::ui::composer) enum Picker {
    Agent,
    Model,
    Effort,
    Mode,
}
