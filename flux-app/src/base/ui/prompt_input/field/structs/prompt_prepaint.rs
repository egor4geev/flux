use gpui::{PaintQuad, Pixels, Point, WrappedLine};

use crate::base::model::prompt_input::field::Geometry;
use crate::base::ui::prompt_input::field::ShapedLine;

pub(in crate::base::ui::prompt_input::field) struct PromptPrepaint {
    pub(in crate::base::ui::prompt_input::field) lines: Vec<ShapedLine>,
    pub(in crate::base::ui::prompt_input::field) geometry: Geometry,
    /// The placeholder instead of empty text.
    pub(in crate::base::ui::prompt_input::field) placeholder: Option<WrappedLine>,
    pub(in crate::base::ui::prompt_input::field) origin: Point<Pixels>,
    pub(in crate::base::ui::prompt_input::field) selection: Vec<PaintQuad>,
    pub(in crate::base::ui::prompt_input::field) cursor: Option<PaintQuad>,
}
