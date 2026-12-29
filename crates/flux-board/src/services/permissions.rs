mod structs {
    pub(super) mod board_permissions_store;
    pub(super) mod permissions_file;
    pub(super) mod stored_grant;
}
mod implementations {
    mod board_permissions_store;
}

pub use structs::board_permissions_store::BoardPermissionsStore;
