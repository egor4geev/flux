use std::rc::Rc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Div, FocusHandle, IntoElement, SharedString, Stateful, Window, div, px,
};

use crate::components as ui;
use crate::i18n::{tr, trf};
use crate::icons::IconName;
use crate::params::Query;
use crate::params::{Control, Param};
use crate::theme::{Theme, UiColors};
use crate::ui::params::implementations::choice_menu::select;
use crate::ui::params::implementations::controls::{
    UNAVAILABLE, fits_beside, flip, radio, row_hover, segments, stepper, way,
};
use crate::ui::params::implementations::field::field;
use crate::ui::params::implementations::keys::by_keys;
use crate::ui::params::implementations::list_field::list;
use crate::ui::params::implementations::secret_field::secret;
use crate::ui::params::implementations::texts::marked;
use crate::ui::params::{Corners, ParamRow, Place, RowKind, State, Target};

/// The padding of a row at its sides.
pub(in crate::ui::params) const PADDING: f32 = 14.;

/// The least height of a row.
const HEIGHT: f32 = 44.;

/// In a window narrower than this the controls stand under the names.
pub(in crate::ui::params) const NARROW: f32 = 760.;

/// The group of a name that leads to its page.
const NAME: &str = "params-name";

impl ParamRow {
    /// The row as it is on the parameter's page.
    pub fn new(param: Param) -> Self {
        Self {
            param,
            kind: RowKind::Page,
            own: None,
            wide: false,
            selected: false,
            corners: Corners::ALL,
        }
    }

    /// The row among the found ones: what was found is marked, the name leads to its page by `go`.
    pub fn found(mut self, query: Query, go: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.kind = RowKind::Found {
            query,
            go: Rc::new(go),
        };
        self
    }

    /// The row among the changed ones: its default is told, the name leads to its page by `go`.
    pub fn among_changed(mut self, go: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.kind = RowKind::Changed { go: Rc::new(go) };
        self
    }

    /// The control the page draws itself (`Control::Own`); `wide` — under the name.
    pub fn own(mut self, control: impl IntoElement, wide: bool) -> Self {
        self.own = Some((control.into_any_element(), wide));
        self
    }

    /// The field stands under the name, over the whole width.
    pub fn wide(mut self) -> Self {
        self.wide = true;
        self
    }

    /// The keyboard is at the row.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
}

/// A row of a card: the text, the control beside it or (`under`, a narrow window) below.
pub(in crate::ui::params) fn row(
    text: impl IntoElement,
    control: Option<AnyElement>,
    under: bool,
    window: &Window,
) -> Div {
    if under || window.viewport_size().width < px(NARROW) {
        return empty_row()
            .flex_col()
            .gap(px(9.))
            .child(div().w_full().min_w_0().child(text))
            .children(control.map(|control| div().w_full().min_w_0().flex().child(control)));
    }
    level_row(text, control)
}

/// The text with the control beside it, however narrow the window is.
pub(in crate::ui::params) fn level_row(text: impl IntoElement, control: Option<AnyElement>) -> Div {
    empty_row()
        .items_center()
        .gap(px(PADDING))
        .child(div().flex_1().min_w_0().child(text))
        .children(control.map(|control| div().flex_none().flex().items_center().child(control)))
}

fn empty_row() -> Div {
    div()
        .relative()
        .w_full()
        .min_h(px(HEIGHT))
        .px(px(PADDING))
        .py(px(8.))
        .flex()
        .justify_center()
}

/// The quiet text under a name.
pub(in crate::ui::params) fn hint(ui: UiColors) -> Div {
    div()
        .mt(px(2.))
        .text_size(px(11.5))
        .line_height(px(16.5))
        .text_color(ui.text_muted)
}

/// A radio list is told in a menu, and what the page draws itself in a menu of its choices, where the
/// parameter is among others.
fn control_among_others(control: Control) -> Control {
    match control {
        Control::Radio(choices) => Control::Select(choices),
        Control::Own(choices) if !choices.is_empty() => Control::Select(choices),
        control => control,
    }
}

/// The name, the hint and what is said under them.
fn text(param: &Param, kind: &RowKind, error: Option<SharedString>, ui: UiColors) -> AnyElement {
    let told = |text: &SharedString| match kind {
        RowKind::Found { query, .. } => marked(text.clone(), query, ui).into_any_element(),
        _ => text.clone().into_any_element(),
    };
    let default = matches!(kind, RowKind::Changed { .. })
        .then(|| param.default_in_words())
        .flatten();
    let go = match kind {
        RowKind::Page => None,
        RowKind::Found { go, .. } | RowKind::Changed { go } => Some(go.clone()),
    };
    let text =
        div()
            .when(!param.enabled, |text| text.opacity(0.5))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .child(
                        div()
                            .min_w_0()
                            .line_height(px(18.))
                            .when(go.is_some(), |name| {
                                name.group_hover(NAME, |style| style.text_color(ui.accent_text))
                            })
                            .child(told(&param.label)),
                    )
                    .when(param.changed(), |line| {
                        line.child(div().flex_none().size(px(6.)).rounded(px(3.)).bg(ui.accent))
                    }),
            )
            .when(!param.hint.is_empty(), |text| {
                text.child(hint(ui).child(told(&param.hint)))
            })
            .children(default.map(|default| {
                hint(ui).child(SharedString::from(trf("Default: {0}", &[&default])))
            }))
            .children(error.map(|error| hint(ui).text_color(ui.error).child(error)));
    match go {
        Some(go) => text
            .id("name")
            .group(NAME)
            .cursor_pointer()
            .tooltip(ui::tooltip(tr("Show in its section"), None))
            .on_click(move |_, window, cx| go(window, cx))
            .into_any_element(),
        None => text.into_any_element(),
    }
}

/// The way back to the default, for a row the page draws itself; the caller shows it for a changed
/// parameter only.
pub fn reset_button(param: &Param, ui: UiColors) -> Stateful<Div> {
    reset_after(param, |_, _| {}, ui)
}

/// The same, `before` the parameter changes.
fn reset_after(
    param: &Param,
    before: impl Fn(&mut Window, &mut App) + 'static,
    ui: UiColors,
) -> Stateful<Div> {
    let default = param.default_in_words().unwrap_or_default();
    let param = param.clone();
    let accent = UiColors {
        text_muted: ui.accent,
        foreground: ui.accent,
        ..ui
    };
    ui::icon_button("reset", IconName::Rollback, accent)
        .size(px(24.))
        .tooltip(ui::tooltip(
            trf("Restore the default: {0}", &[&default]),
            None,
        ))
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            before(window, cx);
            let param = param.clone();
            window.defer(cx, move |window, cx| {
                param.reset(window, cx);
                window.refresh();
            });
        })
}

/// The control and whether it stands under the name.
pub(in crate::ui::params) fn control(
    param: &Rc<Param>,
    state: &State,
    (own, stretched): (Option<(AnyElement, bool)>, bool),
    kind: &RowKind,
    window: &mut Window,
    cx: &mut App,
) -> (Option<AnyElement>, bool) {
    let ui = Theme::ui(cx);
    let narrow = window.viewport_size().width < px(NARROW);
    let text = matches!(param.control, Control::Text { .. });
    let wide = param.control.wide() || stretched || (narrow && text);
    let element = match (&param.control, state) {
        (Control::Switch, State::Choice(row)) => {
            let focus = row.read(cx).focus.clone();
            let switch = ui::switch("switch", param.value == true, ui);
            if matches!(kind, RowKind::Page) {
                // The whole row answers.
                switch.into_any_element()
            } else {
                let param = param.clone();
                let ring = by_keys() && focus.is_focused(window);
                let switch = switch
                    .rounded(px(10.))
                    .track_focus(&focus)
                    .on_click(move |_, window, cx| flip(&param, window, cx));
                ui::focus_halo(switch, "switch-focus", ring, ui).into_any_element()
            }
        }
        (Control::Segments(_), State::Choice(row)) => {
            let segments = segments(param, row, window, cx).into_any_element();
            return (Some(segments), !fits_beside(param));
        }
        (Control::Stepper(_), State::Choice(row)) => {
            stepper(param, row, window, cx).into_any_element()
        }
        (Control::Own(choices), State::Choice(row)) => match (own, kind) {
            (Some((element, wide)), RowKind::Page) => return (Some(element), wide),
            (_, RowKind::Found { go, .. } | RowKind::Changed { go }) => {
                let go = go.clone();
                way(ui)
                    .id("way")
                    .track_focus(&row.read(cx).focus)
                    .cursor_pointer()
                    .on_click(move |_, window, cx| go(window, cx))
                    .into_any_element()
            }
            (None, RowKind::Page) if choices.is_empty() => return (None, false),
            (None, RowKind::Page) => select(param, row, window, cx).into_any_element(),
        },
        (Control::Select(_), State::Choice(row)) => {
            select(param, row, window, cx).into_any_element()
        }
        (_, State::Typed(state)) => field(state, wide, window, cx).into_any_element(),
        (_, State::List(state)) => list(state, cx).into_any_element(),
        (_, State::Secret(state)) => secret(state, param, cx).into_any_element(),
        _ => return (None, false),
    };
    (Some(element), wide)
}

/// Dimmed, and the mouse doesn't get to it.
pub(in crate::ui::params) fn unavailable(control: AnyElement) -> AnyElement {
    div()
        .relative()
        .opacity(UNAVAILABLE)
        .child(control)
        .child(div().absolute().inset_0().occlude())
        .into_any_element()
}

/// A switch on its page: the whole row answers the mouse and the keyboard.
fn whole_switch(
    row: Stateful<Div>,
    param: &Rc<Param>,
    focus: &FocusHandle,
    window: &Window,
    ui: UiColors,
) -> Stateful<Div> {
    let param = param.clone();
    let ring = by_keys() && focus.is_focused(window);
    row.track_focus(focus)
        .cursor_pointer()
        .when(ring, |row| row.bg(ui.accent_soft))
        .hover(move |style| style.bg(row_hover(ui)))
        .on_click(move |_, window, cx| flip(&param, window, cx))
}

impl RenderOnce for ParamRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let Self {
            mut param,
            kind,
            own,
            wide,
            selected,
            corners,
        } = self;
        let on_page = matches!(kind, RowKind::Page);
        if !on_page {
            param.control = control_among_others(param.control);
        }
        let param = Rc::new(param);
        let state = State::of(&param, window, cx);
        if on_page && Target::takes_focus(&param.id, window, cx) && param.enabled {
            state.focus(window, cx);
        }
        let error = state.error(cx);
        let options = match (&param.control, &state) {
            (Control::Radio(_), State::Choice(row)) => {
                Some(radio(&param, row, corners, window, cx))
            }
            _ => None,
        };
        let (control, under) = control(&param, &state, (own, wide), &kind, window, cx);
        let control = match control {
            Some(control) if !param.enabled => Some(unavailable(control)),
            control => control,
        };
        let text = text(&param, &kind, error.clone(), ui);
        let focus = match (&param.control, &state) {
            (Control::Switch, State::Choice(row)) if on_page && param.enabled => {
                Some(row.read(cx).focus.clone())
            }
            _ => None,
        };
        let resets = param.default.is_some() && param.enabled;
        let reset = (resets && (param.changed() || error.is_some()))
            .then(|| reset_after(&param, move |window, cx| state.revert(window, cx), ui));
        // The way back stands by the name when the control is below it.
        let row = if under {
            let text = div()
                .flex()
                .items_center()
                .gap(px(PADDING))
                .child(div().flex_1().min_w_0().child(text))
                .children(reset);
            row(text, control, true, window)
        } else {
            let control = (reset.is_some() || control.is_some()).then(|| {
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .children(reset)
                    .children(control)
                    .into_any_element()
            });
            row(text, control, false, window)
        };
        let radio = options.is_some();
        let row = Corners {
            top: corners.top,
            bottom: corners.bottom && !radio,
        }
        .round(row)
        .when(selected, |row| row.bg(ui.accent_soft))
        .id("row");
        let row = match focus {
            Some(focus) => whole_switch(row, &param, &focus, window, ui),
            None => row,
        };
        let place = on_page.then(|| Place {
            id: param.id.clone(),
            corners,
        });
        div()
            .id(param.id.clone())
            .relative()
            .w_full()
            .children(place)
            .child(row)
            .children(options)
    }
}
