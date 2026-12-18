use crate::base::icons::IconName;

/// What a permission lets a plugin do, in plain words.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::plugins::ui::manager) struct PermissionLine {
    pub(in crate::plugins::ui::manager) icon: IconName,
    pub(in crate::plugins::ui::manager) text: String,
    /// Broad — any server, any program (a shell counts: it runs any), terminals (typing in one runs
    /// anything), Claude Code sessions (they run with the rights the user gave Claude), the whole
    /// home folder or disk: drawn in the warning tone.
    pub(in crate::plugins::ui::manager) broad: bool,
}
