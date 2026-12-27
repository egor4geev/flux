//! Keyboard actions and bindings for the board gallery.

use gpui::{App, KeyBinding, actions};

actions!(
    board_gallery,
    [
        SelectUp,
        SelectDown,
        SelectLeft,
        SelectRight,
        SelectFirst,
        SelectLast,
        Confirm,
        OpenFullScreen,
        Cancel,
        FocusSearch,
        LeaveSearch,
        ClearSearch,
        CommitTitle,
        CancelTitle,
        ZoomIn,
        ZoomOut,
        ZoomReset,
    ]
);

const GALLERY_NAV_CONTEXT: &str = "BoardGallery && !TextInput";

/// Registers the gallery's keyboard shortcuts in the global keymap.
pub fn init(cx: &mut App) {
    let gallery = Some("BoardGallery");
    let gallery_nav = Some(GALLERY_NAV_CONTEXT);
    let search = Some("BoardGallerySearch");
    let title = Some("BoardGalleryTitle");
    flux_base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("up", SelectUp, gallery_nav),
            KeyBinding::new("down", SelectDown, gallery_nav),
            KeyBinding::new("left", SelectLeft, gallery_nav),
            KeyBinding::new("right", SelectRight, gallery_nav),
            KeyBinding::new("home", SelectFirst, gallery_nav),
            KeyBinding::new("end", SelectLast, gallery_nav),
            KeyBinding::new("enter", Confirm, gallery_nav),
            KeyBinding::new("space", Confirm, gallery_nav),
            KeyBinding::new("cmd-enter", OpenFullScreen, gallery),
            KeyBinding::new("escape", Cancel, gallery),
            KeyBinding::new("cmd-f", FocusSearch, gallery),
            KeyBinding::new("/", FocusSearch, gallery_nav),
            KeyBinding::new("cmd-=", ZoomIn, gallery),
            KeyBinding::new("cmd-+", ZoomIn, gallery),
            KeyBinding::new("cmd--", ZoomOut, gallery),
            KeyBinding::new("cmd-0", ZoomReset, gallery),
            KeyBinding::new("down", LeaveSearch, search),
            KeyBinding::new("enter", LeaveSearch, search),
            KeyBinding::new("escape", ClearSearch, search),
            KeyBinding::new("enter", CommitTitle, title),
            KeyBinding::new("escape", CancelTitle, title),
        ],
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gallery_nav_context_excludes_text_input() {
        assert!(GALLERY_NAV_CONTEXT.contains("!TextInput"));
    }
}
