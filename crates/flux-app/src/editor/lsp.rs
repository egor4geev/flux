//! Language servers in a project window, from their configuration and lifetime in `LspStore` to the status bar,
//! the servers popup and the files each server watches.

pub(crate) mod store;

pub(crate) mod settings;
pub(crate) mod status;
pub(crate) mod watch;

pub(crate) use store::*;
