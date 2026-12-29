use std::fmt;

use super::super::enums::validation_error::ValidationError;

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMetadata => write!(f, "invalid telemetry metadata"),
            Self::InvalidBatchId => write!(f, "batch_id must be a canonical UUID v4"),
            Self::InvalidInstallId => write!(f, "install_id must be a canonical UUID v4"),
            Self::InvalidAppVersion => {
                write!(f, "app_version must be semver release or -beta.N[.N]")
            }
            Self::EmptyEvents => write!(f, "events must contain at least 1 item"),
            Self::TooManyEvents { max, actual } => {
                write!(f, "events count {actual} exceeds maximum {max}")
            }
            Self::InvalidEventTimestamp { index } => {
                write!(
                    f,
                    "events[{index}].at is out of allowed UTC timestamp range"
                )
            }
        }
    }
}
