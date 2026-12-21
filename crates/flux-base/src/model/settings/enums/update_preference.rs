/// Update Project's method: asked the first time (as JetBrains IDEs do), then remembered when the
/// user says so.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UpdatePreference {
    #[default]
    Ask,
    Merge,
    Rebase,
}
