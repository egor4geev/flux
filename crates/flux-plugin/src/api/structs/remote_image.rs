//! One generated image for remote delivery.

/// One generated image for remote delivery. The filename is a hint, never a local path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteImage {
    pub media_type: String,
    pub data: Vec<u8>,
    pub caption: Option<String>,
    pub filename: Option<String>,
}
