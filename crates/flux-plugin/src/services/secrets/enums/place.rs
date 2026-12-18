use std::path::PathBuf;

use crate::services::secrets::Store;

/// Where the secrets are kept.
pub(in crate::services::secrets) enum Place<'a> {
    Store(&'a Store),
    /// `FLUX_PLUGIN_SECRETS_FILE`.
    PlainFile(PathBuf),
}
