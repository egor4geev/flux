use gpui::{Bounds, Pixels, Point};

use crate::model::prompt_input::field::Geometry;

pub(in crate::ui::prompt_input::field) struct PromptLayout {
    pub(in crate::ui::prompt_input::field) geometry: Geometry,
    /// Window point of the content's top-left corner (the scroll applied).
    pub(in crate::ui::prompt_input::field) origin: Point<Pixels>,
    pub(in crate::ui::prompt_input::field) bounds: Bounds<Pixels>,
}
