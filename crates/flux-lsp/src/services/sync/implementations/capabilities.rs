use lsp_types::{
    ServerCapabilities, TextDocumentSyncCapability, TextDocumentSyncKind,
    TextDocumentSyncSaveOptions,
};

/// How the server wants `didChange`: `INCREMENTAL`, `FULL`, or `NONE` (not at all; also when the
/// server says nothing).
pub fn change_kind(capabilities: &ServerCapabilities) -> TextDocumentSyncKind {
    match &capabilities.text_document_sync {
        Some(TextDocumentSyncCapability::Kind(kind)) => *kind,
        Some(TextDocumentSyncCapability::Options(options)) => {
            options.change.unwrap_or(TextDocumentSyncKind::NONE)
        }
        None => TextDocumentSyncKind::NONE,
    }
}

/// Whether the server wants `didOpen`/`didClose`. A bare sync kind implies it, as in VS Code.
pub fn open_close(capabilities: &ServerCapabilities) -> bool {
    match &capabilities.text_document_sync {
        Some(TextDocumentSyncCapability::Kind(kind)) => *kind != TextDocumentSyncKind::NONE,
        Some(TextDocumentSyncCapability::Options(options)) => options.open_close.unwrap_or(false),
        None => false,
    }
}

/// Whether the server wants `didSave`, and with the text (`Some(true)`) or without it.
pub fn save_include_text(capabilities: &ServerCapabilities) -> Option<bool> {
    match &capabilities.text_document_sync {
        Some(TextDocumentSyncCapability::Kind(kind)) => {
            (*kind != TextDocumentSyncKind::NONE).then_some(false)
        }
        Some(TextDocumentSyncCapability::Options(options)) => match &options.save {
            Some(TextDocumentSyncSaveOptions::Supported(true)) => Some(false),
            Some(TextDocumentSyncSaveOptions::SaveOptions(save)) => {
                Some(save.include_text.unwrap_or(false))
            }
            Some(TextDocumentSyncSaveOptions::Supported(false)) | None => None,
        },
        None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_capabilities() {
        use lsp_types::{SaveOptions, TextDocumentSyncOptions};
        let mut capabilities = ServerCapabilities::default();
        assert_eq!(change_kind(&capabilities), TextDocumentSyncKind::NONE);
        assert!(!open_close(&capabilities));
        assert_eq!(save_include_text(&capabilities), None);

        capabilities.text_document_sync =
            Some(TextDocumentSyncCapability::Kind(TextDocumentSyncKind::FULL));
        assert_eq!(change_kind(&capabilities), TextDocumentSyncKind::FULL);
        assert!(open_close(&capabilities));
        assert_eq!(save_include_text(&capabilities), Some(false));

        capabilities.text_document_sync = Some(TextDocumentSyncCapability::Options(
            TextDocumentSyncOptions {
                open_close: Some(true),
                change: Some(TextDocumentSyncKind::INCREMENTAL),
                save: Some(TextDocumentSyncSaveOptions::SaveOptions(SaveOptions {
                    include_text: Some(true),
                })),
                ..Default::default()
            },
        ));
        assert_eq!(
            change_kind(&capabilities),
            TextDocumentSyncKind::INCREMENTAL
        );
        assert!(open_close(&capabilities));
        assert_eq!(save_include_text(&capabilities), Some(true));
    }
}
