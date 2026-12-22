/// How Claude asks before acting (`--permission-mode`, `set_permission_mode`; ⇧⇥ in the CLI).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum PermissionMode {
    #[default]
    Default,
    AcceptEdits,
    Plan,
    DontAsk,
    Auto,
    BypassPermissions,
}
