use crate::model::console::RowKey;

/// Outcome of Left/Right keyboard tree navigation in the Agents console.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NavOutcome {
    None,
    Select(RowKey),
    SetFolderCollapsed { folder_id: String, collapsed: bool },
    SetFolderHistoryOpen { folder_id: String, open: bool },
    SetSubagentsCollapsed { parent_key: String, collapsed: bool },
}
