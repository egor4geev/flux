//! The `editors` interface.

use crate::api::editors::TextEdit;
use crate::api::types::Range;

/// The `editors` interface. Ids are the window's (`EditorInfo::id`).
#[derive(Debug, Clone, PartialEq)]
pub enum EditorCall {
    Active,
    List,
    Text(u64),
    Selections(u64),
    SetSelections(u64, Vec<Range>),
    Edit(u64, Vec<TextEdit>),
    Open(String, Option<Range>),
    Save(u64),
}
