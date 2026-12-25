//! A plugin's dialog (API 0.5, `location = "dialog"`): the plugin's view in a card in the middle
//! of the window, over everything — Settings too — as Flux's own dialogs are (the frame, the
//! backdrop, the motion of `Workspace::open_plugin_dialog`). A sign-in, a few steps of a setup.
//!
//! And a plugin's large window (API 0.12, `location = "window"`): the frame of Settings around the
//! view, which takes the height the header leaves ([`DialogFrame::Window`]); Settings give way to
//! it, a dialog opens over it.
//!
//! The header has the window's title and ×; under it the view, as tall as its content up to most
//! of the window, then the content scrolls. `ui.show` opens it and gives its first text field the
//! keyboard (else the dialog itself); `ui.hide`, Esc and × close it, and the keyboard goes back
//! where it was (the Settings page). The plugin hears `tool-window-shown` when it opens and
//! `tool-window-hidden` however it closes. One plugin dialog at a time in a window: showing
//! another closes the first. A dialog shown while a dialog or a popup of the user's is open waits
//! for it, as the plugins' forms do.
//!
//! Keys (context "PluginDialog"): Esc closes, ⇥ / ⇧⇥ go from field to field; ↵ in a field is the
//! view's `submitted`.

/// The enums, one per file.
mod enums {
    pub(super) mod dialog_frame;
}
/// The structs, one per file.
mod structs {
    pub(super) mod plugin_dialog;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod dialog_frame;
    mod frame;
    mod plugin_dialog;
    pub(super) mod presentation;
}

pub use enums::dialog_frame::DialogFrame;
use implementations::presentation::CONTEXT;
pub(crate) use implementations::presentation::Dismiss;
pub use implementations::presentation::init;
pub use structs::plugin_dialog::PluginDialog;
