//! AppKit's geometry for `msg_send!`: points, sizes and rectangles as Objective-C passes them.

/// The structs, one per file.
mod structs {
    pub(super) mod point;
    pub(super) mod rect;
    pub(super) mod size;
}
/// Their Objective-C types.
mod implementations {
    mod point;
    mod rect;
    mod size;
}

pub(crate) use structs::point::Point;
pub(crate) use structs::rect::Rect;
pub(crate) use structs::size::Size;
