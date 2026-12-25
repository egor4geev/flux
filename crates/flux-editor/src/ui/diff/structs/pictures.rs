use crate::ui::diff::PictureSide;

/// The two versions of a picture, shown where a text has its lines.
#[derive(Default)]
pub struct Pictures {
    pub(in crate::ui::diff) left: PictureSide,
    pub(in crate::ui::diff) right: PictureSide,
}
