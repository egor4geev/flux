use std::fmt;

use crate::model::search::SearchError;

impl fmt::Display for SearchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SearchError::InvalidRegex(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for SearchError {}
