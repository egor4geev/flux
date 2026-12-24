use std::fmt;
use std::io;

use flux_base::i18n::trf;
use flux_platform::paths::tilde;

use crate::model::start_failure::StartFailure;

impl StartFailure {
    /// What the system's `error` means for the start of `program`.
    pub(crate) fn of_program(program: &str, error: &io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::NotFound => Self::NoProgram(program.to_string()),
            io::ErrorKind::PermissionDenied => Self::NotAllowed(program.to_string()),
            _ => Self::Other(error.to_string()),
        }
    }

    /// The reason carried by an error of `TerminalView::spawn_with`.
    pub(crate) fn of(error: &io::Error) -> Self {
        error
            .get_ref()
            .and_then(|error| error.downcast_ref::<Self>())
            .cloned()
            .unwrap_or_else(|| Self::Other(error.to_string()))
    }

    /// The same as an error of the system: its text is the reason.
    pub(crate) fn into_error(self) -> io::Error {
        let kind = match self {
            Self::NoFolder(_) | Self::NoProgram(_) => io::ErrorKind::NotFound,
            Self::NotAllowed(_) => io::ErrorKind::PermissionDenied,
            Self::Other(_) => io::ErrorKind::Other,
        };
        io::Error::new(kind, self)
    }
}

impl fmt::Display for StartFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::NoFolder(path) => trf("The folder {0} is gone", &[&tilde(path)]),
            Self::NoProgram(program) => trf("There is no file {0}", &[program]),
            Self::NotAllowed(program) => trf("No permission to run {0}", &[program]),
            Self::Other(message) => message.clone(),
        };
        f.write_str(&text)
    }
}

impl std::error::Error for StartFailure {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reason_survives_the_way_through_an_error() {
        let missing = io::Error::new(io::ErrorKind::NotFound, "Failed to spawn command");
        let failure = StartFailure::of_program("/bin/nosh", &missing);
        assert_eq!(failure, StartFailure::NoProgram("/bin/nosh".into()));
        assert_eq!(failure.to_string(), "There is no file /bin/nosh");
        let error = failure.clone().into_error();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert_eq!(error.to_string(), "There is no file /bin/nosh");
        assert_eq!(StartFailure::of(&error), failure);

        let denied = io::Error::from(io::ErrorKind::PermissionDenied);
        assert_eq!(
            StartFailure::of_program("/etc/hosts", &denied).to_string(),
            "No permission to run /etc/hosts"
        );
        // An error of someone else's keeps its text.
        let other = io::Error::other("no PTY left");
        assert_eq!(StartFailure::of(&other).to_string(), "no PTY left");
        let gone = StartFailure::NoFolder("/tmp/gone".into());
        assert_eq!(gone.to_string(), "The folder /tmp/gone is gone");
    }
}
