use flux_plugin::api::events::UiEvent;

/// What the gallery tells its window: an event for the plugin.
pub enum GalleryEvent {
    Ui(UiEvent),
}
