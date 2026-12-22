use gpui::IntoElement;

use crate::ui::motion::TransitionExt;

impl<E: IntoElement + 'static> TransitionExt for E {}
