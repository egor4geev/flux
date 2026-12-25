/// Where the keyboard is in the form, in the order of ⇥.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::project::ui::new_project) enum Stop {
    Name,
    /// The package's identifier: its "Edit", or its field.
    Identifier,
    Location,
    Preset,
    Task,
    Cancel,
    Create,
}
