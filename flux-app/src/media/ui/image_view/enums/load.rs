use crate::media::ui::image_view::Picture;

pub(in crate::media::ui::image_view) enum Load {
    /// Not read yet: a tab restored or opened behind others reads its picture when first shown,
    /// and goes back here once out of sight for `HIDDEN_RELEASE`.
    Idle,
    Loading,
    Ready(Picture),
    Failed(String),
}
