//! Send and Stop in the corner of the card.

use std::time::Instant;

use gpui::prelude::*;
use gpui::{AnyElement, App, ClickEvent, Context, Div, Hsla, Stateful, Window, div, px};

use crate::ui::composer::Composer;
use flux_base::components as ui;
use flux_base::i18n::{tr, trf};
use flux_base::icons::{IconName, icon};
use flux_base::motion::{self, Appear, TransitionExt};
use flux_base::theme::UiColors;

/// Send / Stop: a circle.
const SIZE: f32 = 31.;

fn round_button(
    id: &'static str,
    name: IconName,
    fill: Hsla,
    glyph: Hsla,
    enabled: bool,
) -> Stateful<Div> {
    div()
        .id(id)
        .size(px(SIZE))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(fill)
        .when(enabled, |button| {
            button
                .cursor_pointer()
                .hover(|style| style.opacity(0.88))
                .active(motion::press)
        })
        .child(icon(name, glyph).size(px(16.)))
}

impl Composer {
    /// Which of Stop and Send the corner shows.
    pub(in crate::ui::composer) fn shown_buttons(
        &self,
        has_message: bool,
        cx: &App,
    ) -> (bool, bool) {
        if self.shell_mode {
            return (false, true);
        }
        let session = self.session.read(cx);
        let working = session.model().is_working();
        let shell_running = session.running_shell().is_some();
        let stop = self.agent.is_none() && (working || shell_running && !has_message);
        (stop, has_message || !stop)
    }

    /// Stop and Send take each other's place (a turn starts or ends, a message is typed while
    /// Claude works): the one that comes pops in where it sits (`POP`).
    pub(in crate::ui::composer) fn note_buttons(
        &mut self,
        has_message: bool,
        window: &Window,
        cx: &App,
    ) {
        let shown = self.shown_buttons(has_message, cx);
        if let Some(before) = self.buttons.replace(shown)
            && before != shown
            && motion::enabled()
        {
            self.swapped = Some((Instant::now(), before));
        }
        if let Some((since, _)) = self.swapped {
            if motion::running(since, motion::POP) {
                window.request_animation_frame();
            } else {
                self.swapped = None;
            }
        }
    }

    /// Send (an accent circle; green in shell mode — Run) and Stop: the agent's turn, or the
    /// running `!` command when the agent is idle.
    pub(in crate::ui::composer) fn render_send(
        &self,
        ui: UiColors,
        has_message: bool,
        blocked: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        // The button that just took the other's place pops in.
        let popping = self
            .swapped
            .filter(|(since, _)| motion::running(*since, motion::POP));
        let pop_in = move |button: AnyElement, was_shown: bool| match popping {
            Some((since, _)) if !was_shown => Appear::pop((0.5, 0.5))
                .scale(0.6)
                .style(div().child(button), motion::progress(since, motion::POP))
                .into_any_element(),
            _ => button,
        };
        let before = popping.map_or((true, true), |(_, before)| before);
        let (stop, send) = self.shown_buttons(has_message, cx);
        let stop = stop.then(|| pop_in(self.stop_button(ui, cx), before.0));
        let send = send.then(|| pop_in(self.send_button(ui, has_message, blocked, cx), before.1));
        div()
            .flex()
            .flex_none()
            .gap(px(4.))
            .pl(px(4.))
            .children(stop)
            .children(send)
    }

    fn stop_button(&self, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let label = match self.session.read(cx).model().is_working() {
            true => tr("Stop"),
            false => tr("Stop the command"),
        };
        // Esc declines a permission first: then the button is the way to stop the turn.
        let keys = (!self.escape_declines(cx)).then(|| "Esc".into());
        round_button(
            "claude-stop",
            IconName::Stop,
            ui.foreground,
            ui.editor,
            true,
        )
        .tooltip(ui::tooltip(label, keys))
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            cx.stop_propagation();
            this.stop_work(cx);
        }))
        .into_any_element()
    }

    fn send_button(
        &self,
        ui: UiColors,
        has_message: bool,
        blocked: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // Send is off while the country check blocks the agent (part «Флаг страны»).
        let off = blocked && !self.shell_mode;
        let ready = has_message && !off;
        let working = self.session.read(cx).model().is_working();
        let enter = Some("↵".into());
        let (label, keys) = if off {
            let agent = self.session.read(cx).descriptor().name.clone();
            (trf("{0} is blocked by the country check", &[&agent]), None)
        } else if self.shell_mode {
            (tr("Run").to_string(), enter)
        } else if self.reply.is_some() {
            (tr("Answer").to_string(), enter)
        } else if working {
            (tr("Send after the turn").to_string(), enter)
        } else {
            (tr("Send").to_string(), enter)
        };
        let fill = if self.shell_mode {
            ui.success
        } else {
            ui.accent
        };
        // It lights up as a message is typed.
        let lit = if ready { 1. } else { 0. };
        let click = cx.listener(|this, _: &ClickEvent, window, cx| {
            cx.stop_propagation();
            this.send(None, window, cx)
        });
        let id = if self.shell_mode {
            "claude-run"
        } else {
            "claude-send"
        };
        div()
            .id(id)
            .flex_none()
            .tooltip(ui::tooltip(label, keys))
            .on_click(click)
            .with_transition("claude-send-lit", lit, motion::FADE, move |slot, lit| {
                slot.child(round_button(
                    "claude-send-circle",
                    IconName::ArrowUp,
                    motion::mix(ui.pressed, fill, lit),
                    motion::mix(ui.text_muted, ui.accent_label(), lit),
                    ready,
                ))
            })
            .into_any_element()
    }
}
