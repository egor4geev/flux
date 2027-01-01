use flux_run::RunError;

use crate::i18n::{tr, trf};

/// Why a configuration can't start, for people.
pub(crate) fn explain(error: &RunError) -> String {
    match error {
        RunError::EmptyCommand => tr("The configuration has no command").to_string(),
        RunError::InvalidCommandSyntax(_) => {
            tr("The command can’t be read: check its quotes").to_string()
        }
        RunError::TestsNotSelectable => {
            tr("This command can’t run single tests: run all of them").to_string()
        }
        RunError::InvalidWorkingDir(folder) => trf("No such working folder: {0}", &[folder]),
        RunError::InvalidToml(reason) => trf("{0} has an error: {1}", &[&".flux/run.toml", reason]),
        RunError::Io(reason) => trf("Couldn’t read the configurations: {0}", &[reason]),
        RunError::SpawnFailed(reason) => trf("The command didn’t start: {0}", &[reason]),
    }
}
