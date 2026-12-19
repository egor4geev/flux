use crate::agents::model::console::{RowId, RowKey, Section};
use gpui::ElementId;

/// A row's element id: its session in its group, not its place — what a row keeps between frames
/// (a question sliding open, its highlight's fade) stays with it as rows come and go above it.
pub(in crate::agents::ui::console) fn row_element_id(key: &RowKey) -> ElementId {
    let group = match key.section {
        Section::Now => "claude-console-now",
        Section::Recent => "claude-console-recent",
        Section::Week => "claude-console-week",
        Section::All => "claude-console-all",
    };
    match &key.id {
        RowId::Live(id) => ElementId::NamedInteger(group.into(), id.as_u64()),
        RowId::Saved(id) => ElementId::NamedChild(Box::new(group.into()), id.clone().into()),
    }
}
