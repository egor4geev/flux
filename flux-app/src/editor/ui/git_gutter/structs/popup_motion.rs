use std::time::Instant;

use crate::base::motion::Leaving;

// --- Popups in motion ---

/// A popup a model draws again every frame — the change popup, the commit popup of the
/// annotations, the tooltip of the scrollbar's marks — in motion: closed, it fades out
/// ([`Leaving`], drawn from what it showed); taking another thing's place (Previous / Next,
/// another line), it glides there and its content fades in. Kept by the model, as the popup is.
/// A candidate for `motion`.
pub(crate) struct PopupMotion<T> {
    /// What was drawn last frame, and the y of what it is about in the document's coordinates
    /// (the scroll added: scrolling moves the popup with the text at once, it doesn't glide).
    pub(in crate::editor::ui::git_gutter) shown: Option<(T, f32)>,
    pub(in crate::editor::ui::git_gutter) leaving: Option<Leaving<T>>,
    /// When the popup last took another thing's place: its content fades in.
    pub(in crate::editor::ui::git_gutter) swapped: Option<Instant>,
    /// When it last moved, and how far it was from its new place then.
    pub(in crate::editor::ui::git_gutter) moved: Option<(Instant, f32)>,
}
