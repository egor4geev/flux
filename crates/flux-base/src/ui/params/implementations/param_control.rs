use std::rc::Rc;

use gpui::prelude::*;
use gpui::{App, Window, div};

use crate::params::{Control, Param};
use crate::ui::params::implementations::controls::fits_beside;
use crate::ui::params::implementations::param_row::{control, unavailable};
use crate::ui::params::{ParamControl, RowKind, State};

impl ParamControl {
    pub fn new(param: Param) -> Self {
        Self { param }
    }
}

/// Few short choices of a list are told side by side, more of them in a menu.
fn alone(mut param: Param) -> Param {
    if let Control::Radio(choices) = &param.control {
        let choices = choices.clone();
        param.control = Control::Segments(choices.clone());
        if !fits_beside(&param) {
            param.control = Control::Select(choices);
        }
    }
    param
}

impl RenderOnce for ParamControl {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let param = Rc::new(alone(self.param));
        let state = State::of(&param, window, cx);
        // As among the changed ones: a switch answers by itself, there is no row around it.
        let kind = RowKind::Changed {
            go: Rc::new(|_, _| {}),
        };
        let (element, _) = control(&param, &state, (None, false), &kind, window, cx);
        let element = match element {
            Some(element) if !param.enabled => Some(unavailable(element)),
            element => element,
        };
        div().id(param.id.clone()).flex().children(element)
    }
}
