use std::sync::Arc;

use crate::services::terminal::Shared;

/// Receives alacritty's events on the I/O thread, with the term locked: it must not lock the term
/// itself.
#[derive(Clone)]
pub(in crate::services::terminal) struct Listener(pub(in crate::services::terminal) Arc<Shared>);
