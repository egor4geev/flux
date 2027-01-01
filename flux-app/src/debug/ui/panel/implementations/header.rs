//! The bar over the panel: what is debugged and how it is doing, the buttons that make it go.

use flux_dap::{DebugStatus, Step};
use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, Context, Div, FontWeight, MouseButton, Pixels, Stateful, Window,
    canvas, div, px,
};

use super::stack_view::spot;
use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::debug::Session;
use crate::debug::actions::{Continue, HidePanel, Pause, Restart, StepInto, StepOut, StepOver};
use crate::debug::api::DebugPanelEvent;
use crate::debug::ui::panel::{BarCommand, DebugPanel, DriverFit, PanelFit};
use crate::i18n::{tr, trf};
use crate::run::StopActive;

const BAR: f32 = 38.;

/// The state is no wider than this, whatever the file is called.
const STATE: f32 = 260.;

const RESTART: &str = "debug-restart";

impl DebugPanel {
    pub(in crate::debug::ui::panel) fn render_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let (ui, fit) = (Theme::ui(cx), self.fit());
        let measure = self.measure(cx).into_any_element();
        let driver = self.render_driver(fit, cx);
        let session = self.debugger.read(cx).session();
        let adapter = session.map(|it| it.adapter_name().to_string());
        let title = session.map(|it| it.title().to_string());
        div()
            .relative()
            .flex_none()
            .h(px(BAR))
            .pl(px(10.))
            .pr(px(8.))
            .flex()
            .items_center()
            .gap(px(if fit.tight { 4. } else { 7. }))
            .border_b_1()
            .border_color(ui.divider)
            .whitespace_nowrap()
            .text_size(px(theme::TEXT_SM))
            .text_color(ui.foreground)
            .child(measure)
            .when(!fit.tight, |bar| {
                bar.child(icon(IconName::Bug, ui.accent).flex_none().size(px(15.)))
            })
            .when(fit.word || session.is_none(), |bar| {
                bar.child(
                    div()
                        .flex_none()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr("Debug")),
                )
            })
            .children(
                adapter
                    .filter(|name| fit.adapter && !name.is_empty())
                    .map(|name| ui::badge(name, ui.text_muted).font_family(theme::code_font())),
            )
            .children(session.map(|session| render_state(session, self.driver.is_some(), fit, ui)))
            // The agent that debugs matters more than the name of what it debugs.
            .children(title.filter(|_| fit.title).map(|title| {
                div()
                    .id("debug-title")
                    .flex_initial()
                    .min_w_0()
                    .truncate()
                    .text_color(ui.text_muted)
                    .tooltip(ui::tooltip(title.clone(), None))
                    .child(title)
            }))
            .child(div().flex_1())
            .children(driver)
            .children(session.map(|session| {
                let commands = self.commands(session, ui);
                let shown = commands.iter().filter(|it| !fit.tight || it.id != RESTART);
                render_commands(shown, ui, cx)
            }))
            .child(
                ui::icon_button("debug-hide", IconName::Close, ui)
                    .tooltip(ui::tooltip(
                        tr("Hide Panel"),
                        ui::shortcut_for(&HidePanel, cx),
                    ))
                    .on_mouse_down(MouseButton::Left, ui::keep_focus)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(DebugPanelEvent::Hide))),
            )
            .into_any_element()
    }

    /// Notes the panel's width: another one draws the panel once more.
    fn measure(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (width, panel) = (self.width.clone(), cx.weak_entity());
        let measure = move |bounds: Bounds<Pixels>, _: &mut Window, cx: &mut App| {
            let now = f32::from(bounds.size.width);
            if width.replace(now) == now {
                return;
            }
            let panel = panel.clone();
            cx.defer(move |cx| {
                panel.update(cx, |_, cx| cx.notify()).ok();
            });
        };
        canvas(measure, |_, _, _, _| {}).absolute().inset_0()
    }

    fn commands(&self, session: &Session, ui: UiColors) -> [BarCommand; 6] {
        let standing = tr("Available while the program is paused");
        let to_go = (!session.can_go()).then_some(standing);
        let runs = !session.looks_standing() && *session.status() == DebugStatus::Running;
        let first = match runs {
            true => BarCommand {
                id: "debug-pause",
                icon: IconName::Pause,
                color: ui.warning,
                name: tr("Pause"),
                unavailable: match session.is_stopping() {
                    true => Some(tr("The program is stopping")),
                    // The debugger hasn't told of its threads yet.
                    false if !session.can_pause() => Some(tr("The program is starting")),
                    false => None,
                },
                action: Box::new(Pause),
                run: |debugger, _| debugger.pause(),
            },
            false => BarCommand {
                id: "debug-continue",
                icon: IconName::Resume,
                color: ui.success,
                name: tr("Continue"),
                unavailable: to_go,
                action: Box::new(Continue),
                run: |debugger, _| debugger.go_on(),
            },
        };
        let step = |id, icon, name, action, run| BarCommand {
            id,
            icon,
            color: ui.foreground,
            name,
            unavailable: to_go,
            action,
            run,
        };
        [
            first,
            step(
                "debug-over",
                IconName::StepOver,
                tr("Step Over"),
                Box::new(StepOver),
                |debugger, _| debugger.step(Step::Over),
            ),
            step(
                "debug-into",
                IconName::StepInto,
                tr("Step Into"),
                Box::new(StepInto),
                |debugger, _| debugger.step(Step::Into),
            ),
            step(
                "debug-out",
                IconName::StepOut,
                tr("Step Out"),
                Box::new(StepOut),
                |debugger, _| debugger.step(Step::Out),
            ),
            BarCommand {
                id: RESTART,
                icon: IconName::Refresh,
                color: ui.foreground,
                name: tr("Restart Debugging"),
                unavailable: None,
                action: Box::new(Restart),
                run: |debugger, cx| debugger.restart(cx),
            },
            BarCommand {
                id: "debug-stop",
                icon: IconName::Stop,
                color: ui.error,
                name: match session.is_attached() {
                    true => tr("Disconnect"),
                    false => tr("Stop Debugging"),
                },
                unavailable: session.is_over().then_some(tr("The program has finished.")),
                // ⌘F2 stops what is looked at: the debugging, else the run.
                action: Box::new(StopActive),
                run: |debugger, cx| debugger.close(cx),
            },
        ]
    }
}

/// The pill with what the session is doing. It doesn't pulse on a pause: nothing goes on. Beside who
/// drives the program (`driven`) it says where the program stands, and why in its tooltip.
fn render_state(session: &Session, driven: bool, fit: PanelFit, ui: UiColors) -> Stateful<Div> {
    let (color, busy) = match session.status() {
        _ if session.looks_standing() => (ui.warning, false),
        DebugStatus::Starting(_) => (ui.accent, true),
        DebugStatus::Failed(_) => (ui.error, false),
        DebugStatus::Ended { .. } => (ui.text_muted, false),
        DebugStatus::Running | DebugStatus::Paused => (ui.success, false),
    };
    let dot = match busy {
        true => ui::pulse_dot("debug-state", 6., color),
        false => div()
            .flex_none()
            .size(px(6.))
            .rounded_full()
            .bg(color)
            .into_any_element(),
    };
    let place = session.execution().filter(|_| session.looks_standing());
    let place = place.map(|(place, _)| spot(&place));
    let words = match &place {
        Some(place) if driven && fit.place => trf("Paused · {0}", &[place]),
        _ if driven && session.looks_standing() => tr("Paused").to_string(),
        _ => session.words(),
    };
    let about = [Some(session.words()), place].into_iter().flatten();
    let about = about.collect::<Vec<_>>().join("\n");
    // With names beside it that can be cut, the state stays whole.
    let whole = fit.title || (driven && fit.driver == DriverFit::Whole);
    ui::badge("", color)
        .id("debug-state-pill")
        .tooltip(ui::tooltip(about, None))
        .gap(px(5.))
        .map(|pill| match whole {
            true => pill.flex_none().max_w(px(STATE)),
            false => pill.flex_initial(),
        })
        .min_w(px(20.))
        .overflow_hidden()
        .child(dot)
        .when(fit.state, |pill| {
            pill.child(div().min_w_0().truncate().child(words))
        })
}

fn render_commands<'a>(
    commands: impl Iterator<Item = &'a BarCommand>,
    ui: UiColors,
    cx: &Context<DebugPanel>,
) -> Div {
    let mut group = div()
        .flex_none()
        .p(px(2.))
        .flex()
        .items_center()
        .gap(px(2.))
        .rounded(px(ui::RADIUS_SM))
        .bg(ui.hover)
        .border_1()
        .border_color(ui.divider);
    for command in commands {
        if command.id == RESTART {
            group = group.child(div().w(px(1.)).h(px(14.)).mx(px(2.)).bg(ui.divider));
        }
        let (enabled, run) = (command.unavailable.is_none(), command.run);
        let about = match command.unavailable {
            Some(why) => format!("{}\n{why}", command.name),
            None => command.name.to_string(),
        };
        let button = div()
            .id(command.id)
            .w(px(26.))
            .h(px(24.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(ui::RADIUS_XS))
            .cursor_pointer()
            .hover(move |button| button.bg(ui.pressed))
            .active(|button| button.opacity(0.7))
            .child(icon(command.icon, command.color).size(px(14.)))
            .tooltip(ui::tooltip(
                about,
                ui::shortcut_for(command.action.as_ref(), cx),
            ))
            .on_mouse_down(MouseButton::Left, ui::keep_focus)
            .when(enabled, |button| {
                button.on_click(cx.listener(move |this, _, _, cx| this.debugger.update(cx, run)))
            });
        group = group.child(ui::available(button, enabled));
    }
    group
}
