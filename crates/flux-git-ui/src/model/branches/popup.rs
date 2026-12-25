//! The branches popup's logic without a window: the rows (the actions, the sections, the branches'
//! tree by prefix, the matches of a query), what a row is across rebuilds, the nodes and whether
//! they start open, a repository as the popup lists it, the items of a branch's submenu.

/// The enums, one per file.
mod enums {
    pub(super) mod node_key;
    pub(super) mod row_id;
    pub(super) mod row_kind;
    pub(super) mod section;
    pub(super) mod top_action;
}
/// The structs, one per file.
mod structs {
    pub(super) mod branch_row;
    pub(super) mod dir;
    pub(super) mod repo_input;
    pub(super) mod row;
    pub(super) mod sub_item;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod branch_row;
    pub(super) mod branch_submenu;
    pub(super) mod branch_tree;
    pub(super) mod dir;
    pub(super) mod node_key;
    pub(super) mod row;
    pub(super) mod section;
    pub(super) mod top_action;
}

pub(crate) use enums::node_key::NodeKey;
pub(crate) use enums::row_id::RowId;
pub(crate) use enums::row_kind::RowKind;
pub(crate) use enums::section::Section;
pub(crate) use enums::top_action::TopAction;
pub(crate) use implementations::branch_submenu::submenu_items;
pub(crate) use implementations::branch_tree::build_rows;
pub(crate) use implementations::branch_tree::row_id;
pub(crate) use structs::branch_row::BranchRow;
pub(crate) use structs::repo_input::RepoInput;
pub(crate) use structs::row::Row;
pub(crate) use structs::sub_item::SubItem;

use structs::dir::Dir;
