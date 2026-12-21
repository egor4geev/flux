#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::model::session) enum ReadyTitleAction {
    None,
    SendNative(String),
    PersistCustom { id: String, title: String },
}
