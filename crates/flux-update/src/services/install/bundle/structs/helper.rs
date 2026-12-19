use std::path::PathBuf;

/// Where the helper writes and what it does after the swap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Helper {
    /// The helper's log.
    pub log: PathBuf,
    /// Where the old bundle goes.
    pub trash: PathBuf,
    /// Open the new bundle after the swap.
    pub relaunch: bool,
    /// Environment the new Flux is opened with (`open --env`): an app opened by `open` doesn't
    /// inherit the helper's, so a Flux on a test profile (`scripts/update-test.sh`,
    /// `first-run.sh`: `FLUX_*_FILE`…) would come back on the user's real one.
    pub env: Vec<(String, String)>,
}
