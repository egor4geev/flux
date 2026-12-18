use gpui::IntoElement;

use crate::base::ui::motion::TransitionExt;

impl<E: IntoElement + 'static> TransitionExt for E {}
