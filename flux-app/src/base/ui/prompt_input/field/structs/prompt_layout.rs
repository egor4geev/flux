use gpui::{Bounds, Pixels, Point};

use crate::base::model::prompt_input::field::Geometry;

pub(in crate::base::ui::prompt_input::field) struct PromptLayout {
    pub(in crate::base::ui::prompt_input::field) geometry: Geometry,
    /// Window point of the content's top-left corner (the scroll applied).
    pub(in crate::base::ui::prompt_input::field) origin: Point<Pixels>,
    pub(in crate::base::ui::prompt_input::field) bounds: Bounds<Pixels>,
}
