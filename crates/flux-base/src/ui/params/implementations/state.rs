use gpui::{App, Focusable as _, SharedString, Window};

use crate::params::{Control, Param};
use crate::ui::params::{Field, ListField, RowState, SecretField, State};

impl State {
    /// The state of the row, made when it is drawn for the first time.
    pub(in crate::ui::params) fn of(param: &Param, window: &mut Window, cx: &mut App) -> Self {
        let key = |kind: &str| SharedString::from(format!("{}#{kind}", param.id));
        match &param.control {
            Control::Text { .. } | Control::Number { .. } | Control::Area { .. } => {
                let state = window
                    .use_keyed_state(key("text"), cx, |window, cx| Field::new(param, window, cx));
                state.update(cx, |field, cx| field.follow(param, window, cx));
                State::Typed(state)
            }
            Control::List { .. } => {
                let state = window.use_keyed_state(key("list"), cx, |window, cx| {
                    ListField::new(param, window, cx)
                });
                state.update(cx, |list, cx| list.follow(param, window, cx));
                State::List(state)
            }
            Control::Secret => {
                State::Secret(window.use_keyed_state(key("secret"), cx, SecretField::new))
            }
            _ => {
                State::Choice(window.use_keyed_state(key("choice"), cx, |_, cx| RowState::new(cx)))
            }
        }
    }

    pub(in crate::ui::params) fn error(&self, cx: &App) -> Option<SharedString> {
        match self {
            State::Typed(field) => field.read(cx).error.clone(),
            State::List(list) => list.read(cx).error.clone(),
            State::Choice(_) | State::Secret(_) => None,
        }
    }

    pub(in crate::ui::params) fn revert(&self, window: &mut Window, cx: &mut App) {
        match self {
            State::Typed(field) => field.update(cx, |field, cx| field.revert(cx)),
            State::List(list) => list.update(cx, |list, cx| list.revert(window, cx)),
            State::Choice(_) | State::Secret(_) => {}
        }
    }

    /// Focuses the control, once the row is drawn. A field takes it itself, not by its stop of the Tab
    /// key: the stop passes the focus on only in the active window.
    pub(in crate::ui::params) fn focus(&self, window: &mut Window, cx: &mut App) {
        let focus = match self {
            State::Choice(row) => row.read(cx).focus.clone(),
            State::Typed(field) => {
                let field = field.clone();
                window.defer(cx, move |window, cx| {
                    field.update(cx, |field, cx| field.enter(window, cx));
                });
                return;
            }
            State::Secret(field) => field.read(cx).input.focus_handle(cx),
            State::List(list) => match list.read(cx).items.first() {
                Some(item) => item.input.focus_handle(cx),
                None => return,
            },
        };
        window.defer(cx, move |window, _| window.focus(&focus));
    }
}
