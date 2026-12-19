pub(in crate::services::storage) enum Unreadable {
    Damaged(String),
    Error(String),
}
