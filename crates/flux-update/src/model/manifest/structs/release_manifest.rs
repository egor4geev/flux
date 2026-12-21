use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::manifest::Platform;
use crate::version::{Channel, Version};

/// A release as `latest.json` describes it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub format: u32,
    pub version: Version,
    pub channel: Channel,
    /// The release's date, `YYYY-MM-DD`.
    pub date: String,
    /// The release notes, Markdown (English).
    #[serde(default)]
    pub notes: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes_url: Option<String>,
    /// By [`platform_key`](crate::platform_key).
    pub platforms: BTreeMap<String, Platform>,
}
