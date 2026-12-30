use crate::run::model::toolbar::ConfigsWritten;

/// Events emitted by the `.flux/run.toml` configuration editor modal.
#[derive(Clone, Debug)]
pub(crate) enum RunConfigModalEvent {
    /// The project's `.flux/run.toml` was written: its configurations are these now.
    Saved(Box<ConfigsWritten>),
}
