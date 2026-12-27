//! What the file finder shows: the query with a place in the file, the rows and their groups, a long
//! path cut in the middle.

/// The enums, one per file.
mod enums {
    pub(super) mod file_row;
}
/// The structs, one per file.
mod structs {
    pub(super) mod board_search;
    pub(super) mod file_query;
    pub(super) mod file_rows;
}
/// Methods and trait implementations by type, free functions by purpose.
mod implementations {
    mod board_search;
    pub(super) mod elision;
    mod file_query;
    mod file_rows;
}

pub(in crate::search) use enums::file_row::FileRow;
pub(in crate::search) use implementations::elision::elide_middle;
pub(in crate::search) use structs::board_search::BoardSearch;
pub(in crate::search) use structs::file_query::FileQuery;
pub(in crate::search) use structs::file_rows::FileRows;
