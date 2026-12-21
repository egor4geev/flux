use std::fmt;

use crate::api::MediaError;

impl fmt::Display for MediaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MediaError::Io(error) => write!(f, "{error}"),
            MediaError::Format(what) => write!(f, "not a playable file: {what}"),
            MediaError::Device(what) => write!(f, "sound device: {what}"),
            MediaError::Unsupported(what) => write!(f, "can't be played here: {what}"),
        }
    }
}

impl std::error::Error for MediaError {}

impl From<std::io::Error> for MediaError {
    fn from(error: std::io::Error) -> Self {
        MediaError::Io(error)
    }
}
