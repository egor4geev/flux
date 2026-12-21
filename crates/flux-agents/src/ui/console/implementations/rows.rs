use crate::model::console::{RowId, RowKey, Section};
use gpui::{ElementId, SharedString};

/// A row's element id: its identity in its group, not its index — what a row keeps between frames
/// (a question sliding open, its highlight's fade) stays with it as rows come and go above it.
pub(in crate::ui::console) fn row_element_id(key: &RowKey) -> ElementId {
    let group = match key.section {
        Section::Folders => "claude-console-folders",
        Section::Now => "claude-console-now",
        Section::FolderHistory => "claude-console-folder-history",
        Section::Recent => "claude-console-recent",
        Section::Week => "claude-console-week",
        Section::All => "claude-console-all",
    };
    match &key.id {
        RowId::Live(id) => ElementId::NamedInteger(group.into(), id.as_u64()),
        RowId::Saved(id) => ElementId::NamedChild(Box::new(group.into()), id.clone().into()),
        RowId::Folder(id) => ElementId::NamedChild(
            Box::new(SharedString::from(format!("{group}-folder")).into()),
            id.clone().into(),
        ),
        RowId::FolderHistory(id) => ElementId::NamedChild(
            Box::new(SharedString::from(format!("{group}-history")).into()),
            id.clone().into(),
        ),
    }
}
