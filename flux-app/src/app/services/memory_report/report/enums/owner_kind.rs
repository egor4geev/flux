/// Who started a child process.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OwnerKind {
    Agent,
    Terminal,
    LanguageServer,
    Plugin,
}
