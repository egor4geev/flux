//! The plugins' services (API 0.5): who takes a message. A plugin with `service = true` runs one
//! more instance for the whole app — the service — next to the instance in each window; they
//! talk by messages (`service.send`) that go straight from one instance's thread into the other's
//! queue (`EventSender`), in order, without the UI thread.
//!
//! Every instance of such a plugin joins the plugin's members when its thread starts — before
//! `activate`, so what it sends there already reaches the others — and leaves when the thread
//! ends. The service hears `window-opened` when a window's instance joins (and `window-closed`
//! when it leaves, or when its plugin restarted on a new project); every window's instance hears
//! `service-started` once the service's `activate` has returned. A service that starts after the
//! windows finds them with `service.windows()`.

/// The structs, one per file.
mod structs {
    pub(super) mod member;
    pub(super) mod members;
    pub(super) mod membership;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod membership;
    pub(super) mod service_messages;
}

pub(crate) use implementations::service_messages::join;
pub use implementations::service_messages::service_running;
pub(crate) use implementations::service_messages::to_service;
pub(crate) use implementations::service_messages::to_windows;
pub(crate) use implementations::service_messages::windows;
pub(crate) use structs::membership::Membership;

use implementations::service_messages::members;
use structs::member::Member;
use structs::members::Members;
