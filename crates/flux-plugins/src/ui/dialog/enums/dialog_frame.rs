use gpui::SharedString;

/// How a plugin's window over the app is framed; `icon` is its asset path.
#[derive(Clone, Debug, PartialEq)]
pub enum DialogFrame {
    /// A dialog (`location = "dialog"`, API 0.5): the title and ×, as tall as its content.
    Dialog { icon: SharedString },
    /// A large window (`location = "window"`, API 0.12): the size the manifest asks for, within the
    /// room of the Flux window.
    Window {
        width: f32,
        height: f32,
        icon: SharedString,
    },
}
