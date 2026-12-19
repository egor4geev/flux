use crate::http::Failure;
use crate::services::check::CheckError;

impl std::fmt::Display for CheckError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CheckError::Offline(message) => write!(f, "No connection to GitHub: {message}"),
            CheckError::Server(message) => write!(f, "{message}"),
            CheckError::UnsupportedFormat {
                version: Some(version),
            } => write!(
                f,
                "Flux {version} can't be installed by this version: download it from the release \
                 page"
            ),
            CheckError::UnsupportedFormat { version: None } => write!(
                f,
                "The new version can't be installed by this one: download it from the release page"
            ),
        }
    }
}

impl std::error::Error for CheckError {}

impl From<Failure> for CheckError {
    fn from(failure: Failure) -> CheckError {
        if failure.offline {
            CheckError::Offline(failure.message)
        } else {
            CheckError::Server(failure.message)
        }
    }
}
