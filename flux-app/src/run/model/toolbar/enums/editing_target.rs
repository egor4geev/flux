/// Which target is currently loaded into the `.flux/run.toml` editor form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EditingTarget {
    /// An existing persisted entry at index `usize` in `saved_project`.
    SavedProject(usize),
    /// Editing a copy of an auto-detected target at index `usize` in `auto_configs`.
    AutoCopy(usize),
    /// A brand-new unsaved draft not yet in `saved_project`.
    NewDraft,
}
