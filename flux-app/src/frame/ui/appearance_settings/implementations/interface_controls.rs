//! The controls of release 0.10.0 on the page Interface: the size of the icons, the density of rows,
//! the code's font and size, the landscapes, what a project opens with.

use gpui::prelude::*;
use gpui::{App, ClickEvent, Context, Div, SharedString, div};

use crate::base::components as ui;
use crate::base::settings::{
    self, AppearanceSettings, Density, FirstPanel, LandscapeScene, LandscapeSettings,
    LandscapeTime, PanelsSettings,
};
use crate::base::theme::{self, Theme};
use crate::frame::ui::appearance_settings::{
    AppearancePage, card, setting_row, switch_setting, with_current,
};
use crate::i18n::{tr, trf};

const ICON_STEPS: [f32; 6] = [12., 14., 16., 18., 20., 22.];

const CODE_STEPS: [f32; 8] = [11., 12., 13., 14., 15., 16., 17., 18.];

/// Changes the appearance and puts it in use: the sizes of the code, every window.
pub(in crate::frame::ui::appearance_settings) fn change_appearance(
    cx: &mut App,
    change: impl FnOnce(&mut AppearanceSettings),
) {
    settings::update_appearance(cx, change);
    theme::apply_fonts(cx);
    cx.refresh_windows();
}

fn change_landscape(cx: &mut App, change: impl FnOnce(&mut LandscapeSettings)) {
    settings::update_landscape(cx, change);
    cx.refresh_windows();
}

fn change_panels(cx: &mut App, change: impl FnOnce(&mut PanelsSettings)) {
    settings::update_panels(cx, change);
    cx.refresh_windows();
}

/// A size as it is written: 13, 12.5.
fn size_label(size: f32) -> SharedString {
    let size = (f64::from(size) * 100.).round() / 100.;
    size.to_string().into()
}

fn scene_name(scene: LandscapeScene) -> &'static str {
    match scene {
        LandscapeScene::Alps => tr("Alps"),
        LandscapeScene::Fjords => tr("Fjords"),
        LandscapeScene::Forest => tr("Conifer forest"),
        LandscapeScene::Fuji => tr("Fuji"),
        LandscapeScene::Kamchatka => tr("Kamchatka"),
        LandscapeScene::Off => tr("No picture"),
    }
}

fn time_name(time: LandscapeTime) -> &'static str {
    match time {
        LandscapeTime::Auto => tr("Auto"),
        LandscapeTime::Morning => tr("Morning"),
        LandscapeTime::Day => tr("Day"),
        LandscapeTime::Evening => tr("Evening"),
        LandscapeTime::Night => tr("Night"),
    }
}

/// A group of settings under its name.
fn group(title: &'static str, content: Div, cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(ui::section_label(title, Theme::ui(cx)))
        .child(content)
}

impl AppearancePage {
    pub(in crate::frame::ui::appearance_settings) fn render_sizes(
        &self,
        cx: &mut Context<Self>,
    ) -> Div {
        let ui = Theme::ui(cx);
        let appearance = settings::appearance(cx);
        let icons = with_current(&ICON_STEPS, Some(appearance.icon_size))
            .into_iter()
            .map(|size| (size, size_label(size)))
            .collect();
        let icons = self.segmented(
            "icon-size",
            icons,
            appearance.icon_size,
            |size, cx| change_appearance(cx, |appearance| appearance.icon_size = size),
            cx,
        );
        let density = self.segmented(
            "density",
            vec![
                (Density::Spacious, tr("Spacious").into()),
                (Density::Compact, tr("Compact").into()),
            ],
            appearance.density,
            |density, cx| change_appearance(cx, |appearance| appearance.density = density),
            cx,
        );
        let rows = vec![
            setting_row(
                tr("Row density"),
                tr("How tall the rows of lists, the tree and the editor are."),
                density,
                ui,
            ),
            setting_row(
                tr("Icon size"),
                tr("The icons of the tool strips. The buttons stay large enough to click."),
                icons,
                ui,
            ),
        ];
        group(tr("Size"), card(rows, ui), cx)
    }

    pub(in crate::frame::ui::appearance_settings) fn render_fonts(
        &self,
        cx: &mut Context<Self>,
    ) -> Div {
        let ui = Theme::ui(cx);
        let current = settings::appearance(cx).code_size;
        let mut sizes = vec![(None, SharedString::from(tr("Auto")))];
        sizes.extend(
            with_current(&CODE_STEPS, current)
                .into_iter()
                .map(|size| (Some(size), size_label(size))),
        );
        let sizes = self.segmented(
            "code-size",
            sizes,
            current,
            |size, cx| change_appearance(cx, |appearance| appearance.code_size = size),
            cx,
        );
        let rows = vec![
            self.render_font_row(cx),
            setting_row(
                tr("Code size"),
                tr("“Auto” fits the size to the row density."),
                sizes,
                ui,
            ),
        ];
        group(tr("Fonts"), card(rows, ui), cx)
    }

    pub(in crate::frame::ui::appearance_settings) fn render_landscape(
        &self,
        cx: &mut Context<Self>,
    ) -> Div {
        let ui = Theme::ui(cx);
        let landscape = settings::landscape(cx);
        let scenes = self.segmented(
            "landscape-scene",
            LandscapeScene::ALL
                .map(|scene| (scene, scene_name(scene).into()))
                .to_vec(),
            landscape.scene,
            |scene, cx| change_landscape(cx, |landscape| landscape.scene = scene),
            cx,
        );
        let mut rows = vec![setting_row(
            tr("Scene"),
            tr("The picture on the start page, in a new chat, an empty editor and What’s New."),
            scenes,
            ui,
        )];
        // Without a picture there is no time of day in it, and nothing to move.
        if landscape.scene != LandscapeScene::Off {
            let times = self.segmented(
                "landscape-time",
                LandscapeTime::ALL
                    .map(|time| (time, time_name(time).into()))
                    .to_vec(),
                landscape.time,
                |time, cx| change_landscape(cx, |landscape| landscape.time = time),
                cx,
            );
            rows.push(setting_row(
                tr("Time of day"),
                tr("On “Auto”, the landscape follows the clock of this computer."),
                times,
                ui,
            ));
            rows.push(self.render_landscape_motion(landscape.motion, cx));
        }
        group(tr("Landscape"), card(rows, ui), cx)
    }

    /// Birds and drifting layers; they rest as well while the animations are off.
    fn render_landscape_motion(&self, on: bool, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let detail = if crate::base::motion::reduce_motion() {
            tr("Motion is reduced in the system’s settings: the picture stays still.")
        } else if !settings::animations(cx) {
            tr("Animations are off: the picture stays still.")
        } else {
            tr("Off — the picture stays, but nothing moves.")
        };
        let toggle = cx.listener(move |_, _: &ClickEvent, _, cx| {
            change_landscape(cx, |landscape| landscape.motion = !on);
            cx.notify();
        });
        switch_setting(
            "landscape-motion",
            tr("Birds and drifting layers"),
            detail,
            on,
            toggle,
            ui,
        )
    }

    pub(in crate::frame::ui::appearance_settings) fn render_project_start(
        &self,
        cx: &mut Context<Self>,
    ) -> Div {
        let ui = Theme::ui(cx);
        let panels = settings::panels(cx);
        let first = self.segmented(
            "first-panel",
            vec![
                (FirstPanel::Agents, tr("Agents").into()),
                (FirstPanel::Files, tr("Files").into()),
            ],
            panels.first,
            |first, cx| change_panels(cx, |panels| panels.first = first),
            cx,
        );
        let mut rows = vec![setting_row(
            tr("Start with"),
            tr("What opens in the middle when you enter a project."),
            first,
            ui,
        )];
        if panels.first == FirstPanel::Agents {
            let on = panels.console;
            let toggle = cx.listener(move |_, _: &ClickEvent, _, cx| {
                change_panels(cx, |panels| panels.console = !on);
                cx.notify();
            });
            rows.push(switch_setting(
                "agents-console",
                tr("Show the agents’ console on the left"),
                tr("The list of chats and folders beside the conversation."),
                on,
                toggle,
                ui,
            ));
        }
        group(tr("When a project opens"), card(rows, ui), cx)
    }

    /// The name of the code's font on its button: the chosen one, or the one Flux found.
    pub(in crate::frame::ui::appearance_settings) fn font_label(
        chosen: Option<&str>,
    ) -> SharedString {
        match chosen {
            // Not installed here: the code is drawn with another.
            Some(chosen) if chosen != theme::code_font() => {
                trf("{0} — not installed", &[&chosen]).into()
            }
            Some(chosen) => chosen.to_string().into(),
            None => trf("Auto · {0}", &[&theme::code_font()]).into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_as_they_are_written() {
        assert_eq!(size_label(13.).as_ref(), "13");
        assert_eq!(size_label(12.5).as_ref(), "12.5");
        assert_eq!(size_label(12.3).as_ref(), "12.3");
    }
}
