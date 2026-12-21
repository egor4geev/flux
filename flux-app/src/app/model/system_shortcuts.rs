//! macOS shortcuts the window server keeps for itself: their keys never reach any app.
//!
//! ⌘Esc (Claude) is the system's "symbolic hot key" No. 73 — Front Row's, an app macOS dropped in
//! 10.7, yet the shortcut is still on in many Macs' keyboard settings (no setting shows it), and with
//! it on the window server swallows ⌘Esc. While Flux runs, that dead shortcut is turned off — again
//! each time a Flux window comes forward, as another Flux that quit turns it back on — and Flux
//! turns it on again when it quits. A shortcut moved to another key is left alone.

/// The structs, one per file.
mod structs {
    #[cfg(target_os = "macos")]
    pub(super) mod window_server;
}
/// The code: freeing ⌘Esc and giving it back, loading the window server's functions.
mod implementations {
    pub(super) mod front_row_shortcut;
    #[cfg(target_os = "macos")]
    pub(super) mod window_server_loading;
}

pub use implementations::front_row_shortcut::claim;
pub use implementations::front_row_shortcut::init;
#[cfg(target_os = "macos")]
use implementations::window_server_loading::window_server;
#[cfg(target_os = "macos")]
use structs::window_server::WindowServer;
