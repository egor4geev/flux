//! Canvas groups and multi-selection: the coloured frames behind blocks (`Flow.zones`) that
//! templates draw, made by the user too.
//!
//! - Selection: ⇧/⌘-click toggles a block, ⇧-drag on the empty canvas draws a marquee, ⌘A takes
//!   every block, Esc lets go. Several blocks drag together and delete as one undo step; the
//!   right panel then shows a small card with their count and actions.
//! - A group: ⌘G (the dock button, the block menu, the card) fits a frame around the selected
//!   blocks and starts renaming it. Its title strip selects and drags it with the blocks inside
//!   (membership as auto-layout sees it: a block's centre in the frame), double-click renames,
//!   the right button opens its menu (rename, colour, select its blocks, ungroup); the corner
//!   handle resizes it. ⇧⌘G or ⌫ on a selected group removes the frame, the blocks stay.

/// The structs, one per file.
mod structs {
    pub(super) mod marquee;
    pub(super) mod zone_drag;
    pub(super) mod zone_resize;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod flows_view;
    mod marquee;
    pub(super) mod zone_title;
}

pub(crate) use implementations::flows_view::*;
use implementations::zone_title::zone_title_metrics;
pub(in crate::flows::ui) use implementations::zone_title::zone_title_size;
pub(crate) use structs::marquee::Marquee;
pub(crate) use structs::zone_drag::ZoneDrag;
pub(crate) use structs::zone_resize::ZoneResize;
