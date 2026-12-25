//! Where a plugin's window opens.

use serde::Deserialize;

/// Where a plugin's window opens.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ToolWindowLocation {
    /// The island on the right, with an icon in the launchpad.
    #[default]
    Island,
    /// A tab among the editor's tabs, without a launchpad icon — something wide: a board, a
    /// preview. `ui.show` opens it (or brings it forward), `ui.hide` and the user close it; the
    /// palette and the window's keys open it too.
    Editor,
    /// The island on the left (API 0.5), in place of the project tree, with an icon among the
    /// launchpad's tools at the top: a list to work from — the chats.
    Left,
    /// A dialog in the middle of the Flux window, over everything — the settings too (API 0.5):
    /// a sign-in, a few steps of a setup. No launchpad icon; `ui.show` opens it, `ui.hide`, Esc
    /// and its × close it (`tool-window-hidden`).
    Dialog,
    /// A block of the plugin's page in Settings, above the manifest's settings (API 0.5): the
    /// title is its heading, the view its content at its own height — a list the plugin keeps
    /// itself (the accounts). No launchpad icon; the page shows it.
    Settings,
    /// A large window over the app, as Flux's settings (API 0.12): `width` × `height` of the
    /// manifest, the plugin's icon and the title in its header. An icon in the launchpad, as an
    /// island has; `ui.show` opens it too, `ui.hide`, Esc and its × close it.
    Window,
}
