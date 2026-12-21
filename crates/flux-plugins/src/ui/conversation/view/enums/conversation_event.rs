use flux_plugin::api::events::UiEvent;

/// What the conversation tells its window: an event for the plugin.
pub enum ConversationEvent {
    Ui(UiEvent),
}
