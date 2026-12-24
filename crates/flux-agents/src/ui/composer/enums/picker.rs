/// The buttons under the field that open a menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::ui::composer) enum Picker {
    Attach,
    Agent,
    /// The model and its effort.
    Model,
    Mode,
}
