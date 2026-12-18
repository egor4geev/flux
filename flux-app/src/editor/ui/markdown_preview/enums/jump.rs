use gpui::ListOffset;

/// Where a jump of the preview goes: by pixels (down — positive) or to a place of the list.
#[derive(Clone, Copy)]
pub(in crate::editor::ui::markdown_preview) enum Jump {
    By(f32),
    To(ListOffset),
}
