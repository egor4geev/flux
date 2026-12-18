/// How Preview Only scrolls: by pixels or by screens (down — positive), to an end.
#[derive(Clone, Copy)]
pub(in crate::editor::ui::markdown_preview) enum ScrollHow {
    By(f32),
    Page(f32),
    Top,
    Bottom,
}
