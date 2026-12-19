use std::sync::Arc;

use gpui::RenderImage;

/// A cached thumbnail decoded off the UI thread so gpui's GPU sprite atlas can be freed explicitly.
/// Decoded when first drawn; let go (keeping its size) when not drawn for a while beyond
/// [`THUMB_BUDGET`](crate::agents::ui::transcript::implementations::transcript_state::THUMB_BUDGET) or when the chat is out of sight for [`THUMB_IDLE`](crate::agents::ui::transcript::implementations::thumbnails::THUMB_IDLE), decoded again when
/// drawn (release 0.9.0, «heap»).
pub(in crate::agents::ui::transcript) enum DecodedThumb {
    Loading,
    Ready {
        image: Arc<RenderImage>,
        width: u32,
        height: u32,
    },
    /// Let go: drawn as a placeholder of the same size until decoded again.
    Released {
        width: u32,
        height: u32,
    },
    /// Let go and being decoded again.
    Reloading {
        width: u32,
        height: u32,
    },
    Failed,
}
