#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::agents::model::session) enum RenameAction {
    Ignore,
    SendNative(String),
    QueueNative {
        title: String,
        start_backend: bool,
    },
    ApplyCustom {
        title: String,
        persist_id: Option<String>,
    },
}
