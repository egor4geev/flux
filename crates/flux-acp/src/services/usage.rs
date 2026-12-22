//! Command invocation for subscription quotas.

use std::path::Path;
use std::time::Duration;

use flux_agent::ProxyConfig;

use crate::services::cli::{CapturedOutput, run_capture};

/// Hard timeout for `agy -p /usage --output-format json`.
const USAGE_TIMEOUT: Duration = Duration::from_secs(15);

/// Runs the quota query on the caller's thread after authentication has been checked.
pub(crate) fn capture_usage(
    executable: &Path,
    proxy: &ProxyConfig,
) -> Result<CapturedOutput, String> {
    run_capture(
        executable,
        &["-p", "/usage", "--output-format", "json"],
        proxy,
        USAGE_TIMEOUT,
    )
}
