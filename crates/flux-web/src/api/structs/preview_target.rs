/// Volatile capability created only from the address the user chose in the chat UI.
/// No deserialization from a board, transcript, plugin or tool argument.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewTarget {
    pub(in crate::api) host: &'static str,
    pub(in crate::api) port: u16,
    pub(in crate::api) path: String,
}
