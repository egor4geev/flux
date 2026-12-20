//! Canvas selection, marquee geometry, group edits and title sizing.

/// The structs, one per file.
mod structs {
    pub(super) mod marquee;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod marquee;
    pub(super) mod selection;
    pub(super) mod zone_edits;
    pub(super) mod zone_title;
}

pub(in crate::flows) use implementations::marquee::update_marquee_hits;
pub(in crate::flows) use implementations::selection::{
    delete_nodes, drag_companions, move_nodes, unique_nodes,
};
pub(in crate::flows) use implementations::zone_edits::{
    add_empty_zone, remove_zones, rename_zone, resize_zone, selected_zones, set_zone_tone,
};
pub(in crate::flows) use implementations::zone_title::{zone_title_metrics, zone_title_size};
pub(crate) use structs::marquee::Marquee;
