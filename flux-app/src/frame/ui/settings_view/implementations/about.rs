//! Settings → About: the mark over a ridge, the version, this computer, the license, and where to get help.

use gpui::prelude::*;
use gpui::{AnyElement, ClickEvent, ClipboardItem, Context, Div, FontWeight, Window, div, px};

use crate::app::feedback;
use crate::base::components as ui;
use crate::base::icons::IconName;
use crate::base::landscape::{Surface, landscape};
use crate::base::params::{Extra, Line, Section as Part, card, column, link, place};
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::model::settings_view::{Group, Section};
use crate::frame::ui::settings_view::{Body, Page, PageIcon, SettingsView, logo_tile};
use crate::i18n::{tr, trf};
use crate::welcome;

/// The mark over the ridge.
const LOGO: f32 = 88.;

/// The picture is higher than the ridge: it fades out under the words.
const PICTURE: f32 = 262.;

/// The column of the facts' names.
const NAMES: f32 = 130.;

/// The place of the facts, for the search.
const FACTS: &str = "about.facts";

const HELP: &str = "about.help";

/// The developer and the repository.
const DEVELOPER: &str = "Egor Ageev";

const REPOSITORY: &str = "github.com/egor4geev/flux";

pub(super) fn page() -> Page {
    let body = Body::Drawn(|view, _, window, cx| view.render_about(window, cx));
    let icon = PageIcon::Named(IconName::Info);
    Page::new(Section::About, Group::Flux, tr("About"), icon, body).extras(|_, _, _| {
        vec![
            Extra::new(FACTS, tr("Version, system and license"))
                .hint(tr("Copied with one click for a report"))
                .words(tr("macos windows computer developer github")),
            Extra::new(HELP, tr("Welcome Guide and keyboard shortcuts")).words(tr("help keys")),
        ]
    })
}

impl SettingsView {
    fn render_about(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let copied = self.about_copied.showing();
        let copy = match copied {
            true => link("about-copy", tr("Copied"), ui).text_color(ui.success),
            false => link("about-copy", tr("Copy Facts"), ui)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.copy_about(cx))),
        };
        let copy = copy.tooltip(ui::tooltip(
            tr("The version, the system, the computer, the agents and the plugins — for a report"),
            None,
        ));
        column()
            .child(
                Part::new("")
                    .child(render_head(window, cx))
                    .child(self.render_actions(cx)),
            )
            .child(
                Part::new(tr("Facts")).side(copy).child(
                    div()
                        .relative()
                        .w_full()
                        .child(place(FACTS))
                        .child(card(facts(ui), ui)),
                ),
            )
            .child(Part::new(tr("Getting Help")).child(card(help(ui), ui)))
            .into_any_element()
    }

    fn render_actions(&self, cx: &Context<Self>) -> Div {
        let ui = Theme::ui(cx);
        div()
            .w_full()
            .flex()
            .flex_wrap()
            .justify_center()
            .gap_2()
            .pt_1()
            .child(
                ui::text_icon_button("about-news", IconName::Sparkle, tr("What's New"), ui)
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(welcome::ShowWhatsNew), cx)
                    }),
            )
            .child(
                ui::text_icon_button("about-updates", IconName::Refresh, tr("Updates"), ui)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.go(Section::Updates, None, window, cx)
                    })),
            )
            .child(
                ui::text_icon_button(
                    "about-report-bug",
                    IconName::Warning,
                    tr("Report a Bug…"),
                    ui,
                )
                .on_click(|_, _, cx| feedback::report_bug(None, cx)),
            )
    }

    /// The facts for a report, with this window's agents and plugins.
    fn copy_about(&mut self, cx: &mut Context<Self>) {
        let text = feedback::system_info_with(&self.plugins, &self.claude, cx).to_text();
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.about_copied.now(cx);
    }
}

/// The mark, the name and the version over the landscape the user chose; with no landscape, on a plain card.
fn render_head(window: &mut Window, cx: &mut Context<SettingsView>) -> Div {
    let ui = Theme::ui(cx);
    let picture = landscape(Surface::About, window, cx);
    let bare = picture.is_none();
    let version = flux_update::current_version();
    let version = match flux_update::Channel::of(&version) {
        flux_update::Channel::Beta => trf("Version {0} · Beta", &[&version]),
        flux_update::Channel::Stable => trf("Version {0}", &[&version]),
    };
    div()
        .relative()
        .w_full()
        .overflow_hidden()
        .rounded(px(ui::RADIUS_LG))
        .border_1()
        .border_color(ui.island_border)
        .bg(ui.editor)
        .children(picture.map(|picture| {
            div()
                .absolute()
                .top_0()
                .left_0()
                .w_full()
                .h(px(PICTURE))
                .child(picture)
        }))
        .child(
            div()
                .relative()
                .w_full()
                .pt(px(if bare { 34. } else { 74. }))
                .pb(px(34.))
                .px(px(20.))
                .flex()
                .flex_col()
                .items_center()
                .text_center()
                .child(logo_tile(LOGO, ui))
                .child(
                    div()
                        .mt(px(18.))
                        .text_size(px(27.))
                        .line_height(px(34.))
                        .font_weight(FontWeight::BOLD)
                        .child("Flux"),
                )
                .child(
                    div()
                        .mt(px(4.))
                        .text_color(ui.text_soft)
                        .child(tr("A fast, minimal code editor with agents")),
                )
                .child(
                    div()
                        .mt(px(8.))
                        .text_size(px(theme::TEXT_SM))
                        .text_color(ui.text_muted)
                        .child(version),
                ),
        )
}

/// "0.10.0 (4f2c19a)": the version, then the commit it is built from, quieter.
fn build(version: &str, ui: UiColors) -> AnyElement {
    let (version, commit) = match version.split_once(" (") {
        Some((version, commit)) => (version, commit.strip_suffix(')')),
        None => (version, None),
    };
    div()
        .flex()
        .items_baseline()
        .gap_2()
        .child(version.to_string())
        .children(commit.map(|commit| {
            div()
                .font_family(theme::code_font())
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(commit.to_string())
        }))
        .into_any_element()
}

/// What this Flux is and what it runs on.
fn facts(ui: UiColors) -> Vec<AnyElement> {
    let machine = feedback::machine();
    // The system's name labels its version: "macOS" — "26.1 (25B78)", "Windows" — "11 24H2 (26100.4061)".
    let system = machine
        .macos
        .strip_prefix(feedback::SYSTEM_NAME)
        .map(str::trim_start)
        .filter(|version| !version.is_empty())
        .unwrap_or(&machine.macos)
        .to_string();
    let repository = link("about-repository", REPOSITORY, ui)
        .on_click(|_, _, cx| cx.open_url(&format!("https://{REPOSITORY}")))
        .into_any_element();
    let text = |text: String| div().child(text).into_any_element();
    [
        (tr("Version"), build(&machine.version, ui)),
        (feedback::SYSTEM_NAME, text(system)),
        (tr("Computer"), text(feedback::computer())),
        (tr("License"), text(env!("CARGO_PKG_LICENSE").to_string())),
        (tr("Developer"), text(DEVELOPER.to_string())),
        (tr("Source code"), repository),
    ]
    .into_iter()
    .map(|(name, value)| {
        div()
            .w_full()
            .min_h(px(36.))
            .flex()
            .items_center()
            .px(px(14.))
            .py(px(5.))
            .child(
                div()
                    .flex_none()
                    .w(px(NAMES))
                    .text_color(ui.text_muted)
                    .child(name),
            )
            .child(div().flex_1().min_w_0().child(value))
            .into_any_element()
    })
    .collect()
}

fn help(ui: UiColors) -> [Line; 2] {
    let open = |id: &'static str| ui::text_button(id, tr("Open"), false, ui);
    [
        Line::new(tr("Welcome Guide"))
            .hint(tr("First steps, agents, Git and plugins"))
            .place(HELP)
            .control(open("about-guide").on_click(|_, window, cx| {
                window.dispatch_action(Box::new(welcome::OpenGuide), cx)
            })),
        Line::new(tr("Keyboard Shortcuts"))
            .hint(tr("The keys worth remembering"))
            .control(open("about-keys").on_click(|_, window, cx| {
                window.dispatch_action(Box::new(welcome::ShowShortcuts), cx)
            })),
    ]
}
