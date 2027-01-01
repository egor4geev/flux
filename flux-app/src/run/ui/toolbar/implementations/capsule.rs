use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use flux_run::{RunConfig, RunState};
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, FontWeight, Hsla, MouseButton, Pixels, Point, Stateful, Window,
    WindowId, div, point, px,
};

use crate::base::components::{self as ui, RADIUS_SM, RADIUS_XS};
use crate::base::icons::{IconName, icon};
use crate::base::motion;
use crate::base::theme::{self, Theme, UiColors};
use crate::i18n::{tr, trf};
use crate::run::actions::{RunActive, StopActive};
use crate::run::model::launching::explain;
use crate::run::model::toolbar::RunToolbarState;
use crate::run::ui::toolbar::enums::capsule_debug::CapsuleDebug;
use crate::run::ui::toolbar::implementations::capsule_debugging::{
    debug_button, debugging_buttons, debugging_pill,
};
use crate::run::ui::toolbar::implementations::language_icon::language_icon;
use crate::run::ui::toolbar::implementations::run_popover::POPOVER_WIDTH;
use crate::run::ui::toolbar::structs::run_capsule_callbacks::{
    RunActionCallback, RunCapsuleCallbacks, RunPredicate,
};

/// Gap between the title bar capsule and the popover below it.
const POPOVER_GAP: f32 = 4.;
const CAPSULE_HEIGHT: f32 = 28.;
const ACTION_WIDTH: f32 = 24.;
const ACTION_HEIGHT: f32 = 22.;

/// Below this width budget the target name is omitted so the action button (`▶`) stays visible.
const MIN_VISIBLE_NAME_WIDTH: f32 = 24.;

thread_local! {
    static CAPSULES: RefCell<HashMap<WindowId, Bounds<Pixels>>> = RefCell::new(HashMap::new());
}

/// Anchor point directly below the Run capsule in `window` (falls back to top-center).
pub(crate) fn capsule_anchor(window: &Window) -> Point<Pixels> {
    CAPSULES
        .with_borrow(|map| map.get(&window.window_handle().window_id()).copied())
        .map(|bounds| point(bounds.right(), bounds.bottom() + px(POPOVER_GAP)))
        .unwrap_or_else(|| {
            point(
                (window.viewport_size().width + px(POPOVER_WIDTH)) / 2.,
                px(ui::TITLE_BAR_HEIGHT + 2.),
            )
        })
}

/// Renders the compact 28 px Run capsule in the window title bar.
pub(crate) fn render_run_capsule(
    state: &RunToolbarState,
    debug: &CapsuleDebug,
    name_max: f32,
    callbacks: RunCapsuleCallbacks,
    cx: &App,
) -> AnyElement {
    let ui = Theme::ui(cx);
    let inner = match state.displayed_config() {
        None => render_empty_capsule(name_max, callbacks.on_open_modal, ui),
        Some(config) => {
            render_configured_capsule(state, config, debug, name_max, callbacks, ui, cx)
        }
    };
    div()
        .flex_none()
        .on_children_prepainted(|children, window, _| {
            if let Some(bounds) = children.first() {
                let id = window.window_handle().window_id();
                CAPSULES.with_borrow_mut(|map| map.insert(id, *bounds));
            }
        })
        .child(inner)
        .into_any_element()
}

fn render_empty_capsule(
    name_max: f32,
    on_open_modal: RunActionCallback,
    ui: UiColors,
) -> Stateful<gpui::Div> {
    let show_label = name_max >= MIN_VISIBLE_NAME_WIDTH;
    div()
        .id("run-capsule-empty")
        .flex_none()
        .h(px(CAPSULE_HEIGHT))
        .when(show_label, |el| el.px_2())
        .when(!show_label, |el| el.px_1p5())
        .flex()
        .items_center()
        .gap_1p5()
        .rounded(px(RADIUS_SM))
        .bg(ui.hover)
        .border_1()
        .border_color(ui.island_border)
        .cursor_pointer()
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.text_muted)
        .hover(move |style| {
            style
                .border_color(ui.elevated_border)
                .text_color(ui.foreground)
        })
        .active(motion::press)
        .tooltip(ui::tooltip(tr("Add run configuration"), None))
        .on_click(move |_, window, cx| on_open_modal(window, cx))
        .child(icon(IconName::Plus, ui.text_muted).size(px(13.)))
        .when(show_label, |el| el.child(tr("Add run config")))
}

fn render_configured_capsule(
    state: &RunToolbarState,
    config: &RunConfig,
    debug: &CapsuleDebug,
    name_max: f32,
    callbacks: RunCapsuleCallbacks,
    ui: UiColors,
    cx: &App,
) -> Stateful<gpui::Div> {
    let selector = render_selector(
        config,
        name_max,
        callbacks.is_popover_open.clone(),
        callbacks.on_toggle_popover.clone(),
        ui,
    );
    let tight = name_max < MIN_VISIBLE_NAME_WIDTH;
    let (status, actions) = match debug {
        CapsuleDebug::Going(here) => (
            Some(debugging_pill(
                here,
                tight,
                callbacks.on_show_debug.clone(),
                ui,
            )),
            debugging_buttons(here, &callbacks, ui, cx),
        ),
        CapsuleDebug::Absent | CapsuleDebug::Ready => {
            // The key is about the chosen configuration; what goes on here may be another one.
            let chosen = state.active_config().map(|active| &active.id) == Some(&config.id);
            let restart_key = ui::shortcut_for(&RunActive, cx).filter(|_| chosen);
            let can_debug = matches!(debug, CapsuleDebug::Ready)
                && !matches!(state.state, RunState::Building | RunState::Running);
            let bug = can_debug.then(|| {
                debug_button(callbacks.on_debug.clone(), callbacks.debug_keys.clone(), ui)
            });
            let mut actions = render_action_buttons(
                &state.state,
                callbacks.on_run,
                callbacks.on_stop,
                callbacks.on_restart,
                restart_key,
                ui,
                cx,
            );
            actions.extend(bug);
            (
                render_status_pill(state, tight, callbacks.on_open_output, ui),
                actions,
            )
        }
    };
    div()
        .id("run-capsule")
        .flex_none()
        .h(px(CAPSULE_HEIGHT))
        .px(px(3.))
        .flex()
        .items_center()
        .gap(px(2.))
        .rounded(px(RADIUS_SM))
        .bg(ui.hover)
        .border_1()
        .border_color(ui.island_border)
        .child(selector)
        .children(status)
        .child(
            div()
                .flex_none()
                .w(px(1.))
                .h(px(14.))
                .mx(px(2.))
                .bg(ui.divider),
        )
        .children(actions)
}

fn render_selector(
    config: &RunConfig,
    name_max: f32,
    is_popover_open: RunPredicate,
    on_toggle_popover: RunActionCallback,
    ui: UiColors,
) -> Stateful<gpui::Div> {
    let (glyph, color) = language_icon(config.language, ui);
    let was_open = Rc::new(Cell::new(false));
    let tip = format!("{} — {}", config.name, config.display_command());
    let show_name = name_max >= MIN_VISIBLE_NAME_WIDTH;
    div()
        .id("run-capsule-selector")
        .h(px(ACTION_HEIGHT))
        .when(show_name, |el| el.px_1p5().gap_1p5())
        .when(!show_name, |el| el.px_1().gap_1())
        .flex()
        .items_center()
        .rounded(px(RADIUS_XS))
        .cursor_pointer()
        .text_size(px(theme::TEXT_SM))
        .text_color(ui.foreground)
        .hover(move |style| style.bg(ui.hover))
        .active(motion::press)
        .tooltip(ui::tooltip(tip, None))
        .capture_any_mouse_down({
            let was_open = was_open.clone();
            move |_, _, cx| was_open.set(is_popover_open(cx))
        })
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            cx.stop_propagation();
            if was_open.get() {
                return;
            }
            on_toggle_popover(window, cx);
        })
        .child(icon(glyph, color).size(px(13.)))
        .when(show_name, |el| {
            el.child(
                div()
                    .max_w(px(name_max))
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .child(config.name.clone()),
            )
        })
        .child(icon(IconName::ChevronDown, ui.dim).size(px(10.)))
}

/// What the run is doing. In a `tight` header the dot alone says it is building or running, its
/// words in the tooltip: the buttons must fit.
fn render_status_pill(
    state: &RunToolbarState,
    tight: bool,
    on_open_output: RunActionCallback,
    ui: UiColors,
) -> Option<AnyElement> {
    match &state.state {
        RunState::Building => Some(
            status_pill_frame("run-pill-building", ui.info, ui)
                .child(ui::pulse_dot("run-build-dot", 6., ui.info))
                .when(!tight, |pill| pill.child(tr("Building…")))
                .when(tight, |pill| {
                    pill.tooltip(ui::tooltip(tr("Building…"), None))
                })
                .into_any_element(),
        ),
        RunState::Running => Some(
            status_pill_frame("run-pill-running", ui.success, ui)
                .font_family(theme::code_font())
                .child(ui::pulse_dot("run-live-dot", 6., ui.success))
                .when(!tight, |pill| pill.child(state.elapsed_label()))
                .when(tight, |pill| {
                    pill.tooltip(ui::tooltip(state.elapsed_label(), None))
                })
                .into_any_element(),
        ),
        RunState::Exited { code } if *code != Some(0) => {
            let label = match code {
                Some(code) => trf("Exit {0}", &[&code.to_string()]),
                None => tr("Error").to_string(),
            };
            Some(
                status_pill_frame("run-pill-error", ui.error, ui)
                    .cursor_pointer()
                    .tooltip(ui::tooltip(tr("Show output in terminal"), None))
                    .on_click(move |_, window, cx| on_open_output(window, cx))
                    .child(div().size(px(6.)).rounded_full().bg(ui.error))
                    .child(label)
                    .into_any_element(),
            )
        }
        RunState::Failed { error } => Some(
            status_pill_frame("run-pill-failed", ui.error, ui)
                .cursor_pointer()
                .tooltip(ui::tooltip(explain(error), None))
                .on_click(move |_, window, cx| on_open_output(window, cx))
                .child(div().size(px(6.)).rounded_full().bg(ui.error))
                .child(tr("Error"))
                .into_any_element(),
        ),
        RunState::Idle | RunState::Exited { .. } => None,
    }
}

pub(super) fn status_pill_frame(
    id: &'static str,
    color: Hsla,
    ui: UiColors,
) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(20.))
        .px_1p5()
        .flex()
        .items_center()
        .gap_1()
        .rounded(px(RADIUS_XS))
        .bg(UiColors::tint(color, 0.16))
        .text_size(px(theme::TEXT_XS))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if color.l < 0.5 {
            Hsla {
                l: color.l * 0.85,
                ..color
            }
        } else {
            ui.foreground
        })
}

fn render_action_buttons(
    run_state: &RunState,
    on_run: RunActionCallback,
    on_stop: RunActionCallback,
    on_restart: RunActionCallback,
    restart_key: Option<gpui::SharedString>,
    ui: UiColors,
    cx: &App,
) -> Vec<AnyElement> {
    match run_state {
        RunState::Building => vec![capsule_action_button(
            "run-action-stop",
            IconName::Stop,
            ui.error,
            tr("Stop"),
            ui::shortcut_for(&StopActive, cx),
            on_stop,
            ui,
        )],
        RunState::Running => vec![
            capsule_action_button(
                "run-action-restart",
                IconName::Refresh,
                ui.text_muted,
                tr("Restart"),
                restart_key,
                on_restart,
                ui,
            ),
            capsule_action_button(
                "run-action-stop",
                IconName::Stop,
                ui.error,
                tr("Stop"),
                ui::shortcut_for(&StopActive, cx),
                on_stop,
                ui,
            ),
        ],
        RunState::Idle | RunState::Exited { .. } | RunState::Failed { .. } => {
            vec![capsule_action_button(
                "run-action-play",
                IconName::Play,
                ui.success,
                tr("Run"),
                ui::shortcut_for(&RunActive, cx),
                on_run,
                ui,
            )]
        }
    }
}

pub(super) fn capsule_action_button(
    id: &'static str,
    glyph: IconName,
    color: Hsla,
    label: &'static str,
    keys: Option<gpui::SharedString>,
    on_click: RunActionCallback,
    ui: UiColors,
) -> AnyElement {
    div()
        .id(id)
        .flex_none()
        .w(px(ACTION_WIDTH))
        .h(px(ACTION_HEIGHT))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_XS))
        .cursor_pointer()
        .hover(move |style| style.bg(ui.pressed))
        .active(motion::press)
        .tooltip(ui::tooltip(label, keys))
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(icon(glyph, color).size(px(13.)))
        .into_any_element()
}
