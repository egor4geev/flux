use crate::services::shell::Escape;

/// Incremental UTF-8 + ANSI-strip decoder for streamed command output.
#[derive(Debug, Default)]
pub struct Decoder {
    pub(in crate::services::shell) partial: Vec<u8>,
    pub(in crate::services::shell) escape: Escape,
    pub(in crate::services::shell) carriage: bool,
}
