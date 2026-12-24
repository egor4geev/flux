//! What a plugin's page has besides its parameters: the lines the plugin writes and the buttons of its
//! commands.

use flux_plugin::api::settings::SettingStatus;
use flux_plugin::api::types::CommandSource;
use flux_plugin::api::ui::Tone;
use flux_plugin::manifest::{SettingKind, SettingSpec};
use gpui::prelude::*;
use gpui::{AnyElement, App, Context, Div, SharedString, div, px};

use crate::CommandOrigin;
use crate::base::components as ui;
use crate::base::motion::{self, TransitionExt as _};
use crate::base::params::Line;
use crate::base::theme::{Theme, UiColors};
use crate::ui::settings::{PluginSettingsPage, busy_dot, tone_color};

impl PluginSettingsPage {
    /// The plugin's line: its text in its tone, a pulsing dot while it works; until it writes one,
    /// the manifest's text. The buttons next to it in the manifest are at its end (Sign In, Sign Out).
    pub(super) fn status_line(
        &self,
        spec: &SettingSpec,
        buttons: &[&SettingSpec],
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Line {
        let status = self
            .plugins
            .read(cx)
            .setting_status(&self.plugin, &spec.key)
            .cloned()
            .unwrap_or_else(|| self.first_status(spec, cx));
        let title = self.tr(&spec.title, cx);
        // A new status fades in, its color gliding to the new tone ("Checking…" → "Connected").
        let text = SharedString::from(status.text);
        let tone = if status.tone == Tone::Normal {
            ui.text_muted
        } else {
            tone_color(status.tone, ui)
        };
        let told = div()
            .flex()
            .items_center()
            .gap_2()
            .min_w_0()
            .when(status.busy, |line| line.child(busy_dot(&spec.key, ui)))
            .child(motion::Appear::fade().apply(text.clone(), div().min_w_0().child(text)))
            .with_transition(
                SharedString::from(format!("plugin-setting-tone-{}", spec.key)),
                tone,
                motion::FADE,
                |line, color| line.text_color(color),
            );
        let line = Line::new(title).hint(told);
        if buttons.is_empty() {
            return line;
        }
        line.control(self.buttons(buttons, cx))
    }

    fn first_status(&self, spec: &SettingSpec, cx: &App) -> SettingStatus {
        SettingStatus {
            text: spec
                .default
                .as_str()
                .map(|text| self.tr(text, cx).to_string())
                .unwrap_or_default(),
            tone: Tone::Muted,
            busy: false,
        }
    }

    /// Buttons on their own: one that doesn't fit goes to the next line.
    pub(super) fn buttons_line(
        &self,
        buttons: &[&SettingSpec],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        div()
            .px(px(14.))
            .py(px(8.))
            .child(self.buttons(buttons, cx))
            .into_any_element()
    }

    fn buttons(&self, specs: &[&SettingSpec], cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let buttons: Vec<_> = specs
            .iter()
            .filter_map(|spec| {
                let SettingKind::Button { command, argument } = &spec.kind else {
                    return None;
                };
                let enabled = self.plugins.read(cx).command_enabled(&self.plugin, command);
                let button = ui::text_button(
                    SharedString::from(format!("plugin-setting-{}", spec.key)),
                    self.tr(&spec.title, cx),
                    false,
                    ui,
                );
                let hint = spec.description.as_deref().map(|text| self.tr(text, cx));
                let (command, argument) = (command.clone(), argument.clone());
                Some(
                    ui::available(button, enabled)
                        .when(enabled, |button| {
                            button.on_click(cx.listener(move |this, _, _, cx| {
                                this.press(&command, argument.clone(), cx);
                            }))
                        })
                        .when_some(hint, |button, hint| button.tooltip(ui::tooltip(hint, None))),
                )
            })
            .collect();
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .children(buttons)
    }

    /// A button: runs the plugin's command, from Settings, with the button's argument.
    fn press(&mut self, command: &str, argument: Option<String>, cx: &mut Context<Self>) {
        let origin = CommandOrigin::with_argument(CommandSource::Settings, argument);
        let plugin = self.plugin.clone();
        self.plugins.update(cx, |store, cx| {
            store.run_command(&plugin, command, Some(&origin), cx)
        });
    }
}
