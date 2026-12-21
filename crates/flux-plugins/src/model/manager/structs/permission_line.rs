use crate::base::icons::IconName;

/// What a permission lets a plugin do, in plain words.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PermissionLine {
    pub(crate) icon: IconName,
    pub(crate) text: String,
    /// Broad — any server, any program (a shell counts: it runs any), terminals (typing in one runs
    /// anything), Claude Code sessions (they run with the rights the user gave Claude), the whole
    /// home folder or disk: drawn in the warning tone.
    pub(crate) broad: bool,
}
