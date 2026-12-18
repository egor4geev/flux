use crate::plugins::ui::settings::RecordInput;

/// A record of a `records` setting: its card.
pub(in crate::plugins::ui::settings) struct RecordCard {
    pub(in crate::plugins::ui::settings) id: u64,
    /// A field's input per field of the setting, in its order.
    pub(in crate::plugins::ui::settings) inputs: Vec<RecordInput>,
    pub(in crate::plugins::ui::settings) expanded: bool,
}
