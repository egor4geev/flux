//! File names, row geometry, navigation, changes to the tree and file transfer decisions.

/// The enums, one per file.
mod enums {
    pub(super) mod edit_target;
}
/// The structs, one per file.
mod structs {
    pub(super) mod clipboard;
}
/// Free functions by purpose.
mod implementations {
    pub(super) mod file_names;
    pub(super) mod file_transfer;
    pub(super) mod navigation;
    pub(super) mod row_changes;
    pub(super) mod row_layout;
}

pub(in crate::project) use enums::edit_target::EditTarget;
pub(in crate::project) use implementations::file_names::{
    check_name, display_name, relative_path, stem_range,
};
pub(in crate::project) use implementations::file_transfer::{
    can_drop_into, children_rows, drop_band, drop_dir, files_drop_dir, paste_source,
};
pub(in crate::project) use implementations::navigation::{
    is_empty_list_hit, keep_selection_visible, list_index, list_row, new_entry_slot, row_index,
};
pub(in crate::project) use implementations::row_changes::{
    changed_paths, moved, reflow, removed, renamed_on_disk, renamed_to,
};
pub(in crate::project) use implementations::row_layout::{
    CHEVRON_WIDTH, ICON_GAP, INDENT, NAME_GAP, ROW_INSET, ROW_PADDING, name_offset,
};
pub(in crate::project) use structs::clipboard::Clipboard;
