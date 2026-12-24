use crate::project::ui::new_project::CreatedProject;

/// How far the project has got.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::project::ui::new_project) enum Phase {
    #[default]
    Editing,
    /// The files are on their way to the disk: a second press does nothing.
    Writing,
    /// They are there, and the project isn't open yet.
    Created(CreatedProject),
}
