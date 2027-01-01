//! Which chats have read text of other people ([`TaintSource`]), a small file for each next to the
//! rest that is kept of it. Not every agent keeps the names of its tools in the history, and a chat
//! stays what it is after a restart.

mod structs {
    pub(super) mod saved_taint;
}

mod implementations {
    pub(super) mod storing;
}

pub(crate) use implementations::storing::{flush, load, queue};
use structs::saved_taint::SavedTaint;
