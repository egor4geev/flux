use flux_plugin::api::events::UiInput;

pub enum PluginViewEvent {
    /// The user did something with an element.
    Input(UiInput),
    /// The window's hide button, ⇧Esc.
    #[allow(dead_code)] // The island hides the window itself (`notifications_panel::Hide`).
    Hide,
}
