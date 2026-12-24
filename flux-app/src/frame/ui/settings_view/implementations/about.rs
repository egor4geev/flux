//! Settings → About: the version, this computer, the license, Report a Bug… and Copy.

use gpui::prelude::*;
use gpui::{ClipboardItem, Context, Div, FontWeight, div, px};

use crate::app::feedback;
use crate::base::components as ui;
use crate::base::icons::IconName;
use crate::base::theme::{self, Theme};
use crate::frame::model::settings_view::{Group, Section};
use crate::frame::ui::settings_view::{Body, Page, PageIcon, SettingsView, logo_tile, plain};
use crate::i18n::tr;

/// About: the logo tile and the column of row labels.
const ABOUT_LOGO_SIZE: f32 = 64.;

const ABOUT_LABEL_WIDTH: f32 = 120.;

/// The developer and the repository, for About.
const DEVELOPER: &str = "Egor Ageev";

const REPOSITORY: &str = "github.com/egor4geev/flux";

pub(super) fn page() -> Page {
    let body = Body::Drawn(|view, _, _, cx| view.render_about(cx).into_any_element());
    let icon = PageIcon::Named(IconName::Info);
    Page::new(Section::About, Group::Flux, tr("About"), icon, body)
}

impl SettingsView {
    /// About: the logo with the name, version, and description; then the facts in rows — the build,
    /// this Mac — and the buttons of a report.
    pub(super) fn render_about(&self, cx: &mut Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        let version = env!("CARGO_PKG_VERSION");
        let machine = feedback::machine();
        let identity = div()
            .flex()
            .items_center()
            .gap_4()
            .child(logo_tile(ABOUT_LOGO_SIZE, ui))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .text_size(px(theme::TEXT_XL))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(ui.foreground)
                                    .child("Flux"),
                            )
                            .child(ui::badge(format!("v{version}"), ui.accent_text))
                            // A beta says so (part 10.8).
                            .when(
                                flux_update::Channel::of(&flux_update::current_version())
                                    == flux_update::Channel::Beta,
                                |row| row.child(ui::badge(tr("Beta"), ui.warning)),
                            ),
                    )
                    .child(
                        div()
                            .text_color(ui.text_muted)
                            .child(tr("A fast, minimal code editor")),
                    ),
            );
        let repository = div()
            .id("about-repository")
            .text_color(ui.accent_text)
            .cursor_pointer()
            .hover(|style| style.underline())
            .on_click(|_, _, cx| cx.open_url(&format!("https://{REPOSITORY}")))
            .child(REPOSITORY)
            .into_any_element();
        // The system's name labels its version: "macOS" — "26.1 (25B78)", "Windows" — "11 24H2
        // (26100.4061)".
        let version = machine
            .macos
            .strip_prefix(feedback::SYSTEM_NAME)
            .map(str::trim_start)
            .filter(|version| !version.is_empty())
            .unwrap_or(&machine.macos)
            .to_string();
        let facts = [
            (tr("Version"), plain(machine.version.clone(), ui)),
            (feedback::SYSTEM_NAME, plain(version, ui)),
            (tr("Computer"), plain(feedback::computer(), ui)),
            (tr("License"), plain(env!("CARGO_PKG_LICENSE"), ui)),
            (tr("Developer"), plain(DEVELOPER, ui)),
            (tr("Source code"), repository),
        ];
        // Copy last: «Copied» is wider and moves nothing.
        let buttons = div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                ui::text_button("about-report-bug", tr("Report a Bug…"), false, ui)
                    .on_click(|_, _, cx| feedback::report_bug(None, cx)),
            )
            .child(
                ui::copy_button("about-copy", &self.about_copied, ui)
                    .tooltip(ui::tooltip(
                        tr("The version, macOS, the computer and the plugins — for a report"),
                        None,
                    ))
                    .on_click(cx.listener(|this, _, _, cx| this.copy_about(cx))),
            );
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(identity)
            .child(ui::divider(ui))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .children(facts.into_iter().map(|(label, value)| {
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .flex_none()
                                    .w(px(ABOUT_LABEL_WIDTH))
                                    .text_color(ui.dim)
                                    .child(label),
                            )
                            .child(value)
                    })),
            )
            .child(buttons)
    }

    /// About → Copy: the facts for a report, with this window's plugins.
    fn copy_about(&mut self, cx: &mut Context<Self>) {
        let text = feedback::system_info_with(&self.plugins, cx).to_text();
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.about_copied.now(cx);
    }
}
