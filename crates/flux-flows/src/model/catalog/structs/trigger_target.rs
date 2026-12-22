/// A plugin trigger's target (API 0.9): the payload field a flow binds by
/// `settings.filter[<field>]`, and the picker's title translated by the plugin ("Chat" → «Чат»).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TriggerTarget {
    pub field: String,
    pub title: String,
}
