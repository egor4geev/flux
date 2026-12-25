//! Project search queries, file name hits, result rows, selection and preview ranges.

/// The enums, one per file.
mod enums {
    pub(super) mod heading;
    pub(super) mod pick;
    pub(super) mod preview_place;
    pub(super) mod row;
    pub(super) mod status;
}
/// The structs, one per file.
mod structs {
    pub(super) mod file_hit;
    pub(super) mod named_files;
    pub(super) mod search_frame;
}
/// Methods and trait implementations by type, free functions by purpose.
mod implementations {
    pub(super) mod named_files;
    pub(super) mod query;
    pub(super) mod result_labels;
    pub(super) mod result_rows;
    mod search_frame;
}

pub(in crate::search) use enums::heading::Heading;
pub(in crate::search) use enums::pick::Pick;
pub(in crate::search) use enums::preview_place::PreviewPlace;
pub(in crate::search) use enums::row::Row;
pub(in crate::search) use enums::status::Status;
pub(in crate::search) use implementations::named_files::NAMED_FILES_EXPANDED;
pub(in crate::search) use implementations::query::search_query;
pub(in crate::search) use implementations::result_labels::{
    single_line_label, split_named, split_path, status_text,
};
pub(in crate::search) use implementations::result_rows::{
    add_files, display_text, fallback_row, layout, location_for, match_count, match_ordinal,
    next_selectable_row, picked, preview_matches, row_of_named, row_of_pick, rows_of_file,
    selected_match, step_rows,
};
pub(in crate::search) use structs::file_hit::FileHit;
pub(in crate::search) use structs::named_files::NamedFiles;
pub(in crate::search) use structs::search_frame::SearchFrame;
