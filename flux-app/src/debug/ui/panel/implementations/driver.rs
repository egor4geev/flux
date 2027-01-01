//! Who makes the program go when an agent has started it: the agent, or the user who has taken it
//! over. The user's own steps work either way and take nothing over.

use gpui::prelude::*;
use gpui::{Context, Div, MouseButton, SharedString, Stateful, div, px};

use crate::base::components as ui;
use crate::base::icons::{IconName, icon};
use crate::base::theme::{Theme, UiColors};
use crate::debug::api::{AgentDriver, DebugPanelEvent};
use crate::debug::ui::panel::{DebugPanel, DriverFit, PanelFit};
use crate::i18n::{tr, trf};

const BUTTON: f32 = 24.;

impl DebugPanel {
    pub(in crate::debug::ui::panel) fn render_driver(
        &self,
        fit: PanelFit,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let ui = Theme::ui(cx);
        let driver = self.driver.as_ref()?;
        // Over: there is nothing to drive, its chat is still one press away.
        let session = self.debugger.read(cx).session()?;
        let live = !session.is_over();
        let chat = driver.chat;
        let words = driver_words(driver);
        let said = match (fit.driver, driver.taken) {
            (DriverFit::Whole, _) => Some(words.clone()),
            (DriverFit::Short, true) => Some(tr("You have control").to_string()),
            (DriverFit::Short, false) => Some(tr("Debugged by the agent").to_string()),
            (DriverFit::Sign, _) => None,
        };
        let color = if driver.taken { ui.success } else { ui.accent };
        let about = match live {
            true if fit.tight => format!("{words}\n{}", tr("Open the agent's chat")),
            true => tr("Open the agent's chat").to_string(),
            false => trf("Debugged by the agent · {0}", &[&driver.title]),
        };
        let said = (live && !fit.tight).then(|| {
            div()
                .id("debug-driver")
                .flex_initial()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(5.))
                .tooltip(ui::tooltip(words, None))
                .child(icon(sign(driver), color).flex_none().size(px(13.)))
                .children(said.map(|said| div().min_w_0().truncate().child(said)))
        });
        let (glyph, colors) = match live && fit.tight {
            true => {
                let text_muted = color;
                (sign(driver), UiColors { text_muted, ..ui })
            }
            false => (IconName::Chat, ui),
        };
        let open = button(
            "debug-agent-chat",
            glyph,
            tr("Agent's Chat"),
            fit.chat,
            colors,
        )
        .tooltip(ui::tooltip(about, None))
        .on_click(cx.listener(move |_, _, _, cx| {
            cx.stop_propagation();
            cx.emit(DebugPanelEvent::OpenChat(chat));
        }));
        let hand = live.then(|| self.render_hand(driver.taken, fit, ui, cx));
        Some(
            div()
                // The short words are whole: the state beside them gives way first.
                .map(|group| match fit.driver {
                    DriverFit::Whole => group.flex_initial().min_w_0(),
                    _ => group.flex_none(),
                })
                .flex()
                .items_center()
                .gap(px(if fit.tight { 2. } else { 6. }))
                .children(said)
                .child(open)
                .children(hand),
        )
    }

    fn render_hand(
        &self,
        taken: bool,
        fit: PanelFit,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (id, sign, label, about) = match taken {
            true => (
                "debug-give-back",
                IconName::Agent,
                tr("Return to Agent"),
                tr("Return to the agent: it goes on from here"),
            ),
            false => (
                "debug-take-over",
                IconName::Hand,
                tr("Take Over"),
                tr("Take over: you go on, the agent waits"),
            ),
        };
        button(id, sign, label, fit.hand, ui)
            .tooltip(ui::tooltip(about, None))
            .on_click(cx.listener(move |_, _, _, cx| {
                cx.stop_propagation();
                cx.emit(match taken {
                    true => DebugPanelEvent::GiveBack,
                    false => DebugPanelEvent::TakeOver,
                });
            }))
    }
}

fn sign(driver: &AgentDriver) -> IconName {
    match driver.taken {
        true => IconName::Hand,
        false => IconName::Agent,
    }
}

fn driver_words(driver: &AgentDriver) -> String {
    match driver.taken {
        true => tr("You have control · the agent waits").to_string(),
        false => trf("Debugged by the agent · {0}", &[&driver.title]),
    }
}

fn button(
    id: &'static str,
    sign: IconName,
    label: impl Into<SharedString>,
    words: bool,
    ui: UiColors,
) -> Stateful<Div> {
    match words {
        false => ui::icon_button(id, sign, ui).flex_none(),
        true => ui::text_icon_button(id, sign, label, ui)
            .flex_none()
            .h(px(BUTTON))
            .px(px(8.))
            .text_size(px(11.5)),
    }
    .on_mouse_down(MouseButton::Left, ui::keep_focus)
}
