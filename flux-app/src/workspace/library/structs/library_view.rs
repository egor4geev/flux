use crate::workspace::library::StandalonePage;
use flux_board::{
    StandalonePageBounds, StoredBoard, gallery::BoardGallery, standalone::StandaloneBoard,
};
use gpui::{Entity, EntityId, Subscription};
use std::collections::HashMap;

#[derive(Default)]
pub(in crate::workspace) struct LibraryView {
    pub(in crate::workspace::library) gallery: Option<Entity<BoardGallery>>,
    pub(in crate::workspace::library) gallery_sub: Option<Subscription>,
    pub(in crate::workspace::library) standalone: Option<Entity<StandaloneBoard>>,
    pub(in crate::workspace::library) solo_sub: Option<Subscription>,
    pub(in crate::workspace::library) closing_standalone: Option<Entity<StandaloneBoard>>,
    pub(in crate::workspace::library) closing_sub: Option<Subscription>,
    pub(in crate::workspace::library) pending_delete: Option<String>,
    pub(in crate::workspace::library) pending_board: Option<(u64, StoredBoard)>,
    pub(in crate::workspace::library) page: Option<StandalonePage>,
    pub(in crate::workspace::library) bounds: Option<StandalonePageBounds>,
    pub(in crate::workspace::library) epoch: u64,
    pub(in crate::workspace::library) links: HashMap<(EntityId, String), String>,
    pub(in crate::workspace::library) refreshing: HashMap<(EntityId, String), (String, u64)>,
}
