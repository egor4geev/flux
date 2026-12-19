//! The interfaces whose work the window does: terminals, proposals, Git, the problems, the browser
//! and the clipboard, Claude's sessions, contexts (and `editors.close`, in `host`). Each call becomes a [`WindowCall`]; the
//! plugin's thread waits for the window's [`WindowReply`] to the calls that return something (the
//! wait doesn't count toward its time limit) and doesn't wait for the others. Permissions are
//! checked here, before the window hears of the call.

/// The code, by purpose: the WIT interfaces answered for the plugin's `State`, `HostState`'s
/// methods (named as its file), the functions.
mod implementations {
    pub(super) mod host_state;
    pub(super) mod refusals;
    pub(super) mod system_host;
    pub(super) mod workspace_host;
}

pub(crate) use implementations::refusals::missing;
#[cfg(test)]
pub(crate) use implementations::system_host::local_time_zone;
#[cfg(test)]
pub(crate) use implementations::system_host::local_utc_offset;
