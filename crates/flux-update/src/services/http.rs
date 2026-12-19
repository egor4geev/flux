//! Reading URLs: `https://`, `http://` (a local feed for manual checks) and `file://`.

/// The structs, one per file.
mod structs {
    pub(super) mod failure;
}
/// The code: the failure's constructor, reading URLs, `file://` paths, the words of a failure.
mod implementations {
    mod failure;
    pub(super) mod failure_messages;
    pub(super) mod file_urls;
    pub(super) mod url_reading;
}

use implementations::failure_messages::{describe, rate_limited};
pub(crate) use implementations::file_urls::file_path;
pub(crate) use implementations::url_reading::{download, read};
pub(crate) use structs::failure::Failure;
