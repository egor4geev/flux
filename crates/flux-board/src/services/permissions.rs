mod structs {
    pub(super) mod board_permissions_store;
    pub(super) mod permissions_file;
    pub(super) mod shared_sites;
    pub(super) mod stored_grant;
}
mod implementations {
    mod board_permissions_store;
    mod shared_sites;
}

pub use structs::board_permissions_store::BoardPermissionsStore;
pub use structs::shared_sites::SharedSites;
