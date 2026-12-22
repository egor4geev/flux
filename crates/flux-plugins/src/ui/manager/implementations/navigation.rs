use gpui::{App, KeyBinding, actions};

actions!(plugin_manager, [SelectNext, SelectPrevious]);

pub fn init(cx: &mut App) {
    // ↑ / ↓ go through the list from its search field.
    let context = Some("PluginManager");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("down", SelectNext, context),
            KeyBinding::new("up", SelectPrevious, context),
        ],
    );
}
