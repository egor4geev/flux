//! Settings → Diagnostics: the state of what Flux works with, the facts for a bug report as they go into it, and
//! the ways to write to us. Nothing is sent from here: the forms open in the browser.

use std::time::{SystemTime, UNIX_EPOCH};

use flux_git::cli::GitCommand;
use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, ClipboardItem, Context, Div, Hsla, SharedString, Window, div, px,
};

use crate::app::diagnostics::{self, Check, Finding};
use crate::app::menu::{ReportCrash, RevealCrash};
use crate::app::{feedback, log, updates};
use crate::base::components as ui;
use crate::base::icons::IconName;
use crate::base::params::{Extra, Line, Section as Part, card, column, link, place};
use crate::base::theme::{self, Theme, UiColors};
use crate::base::{agent_registry, settings};
use crate::frame::model::settings_view::{Group, Section};
use crate::frame::ui::settings_view::{Body, Page, PageIcon, SettingsView};
use crate::i18n::{tr, trf, trn};
use crate::plugins::catalog;

/// The places of the page the search leads to.
const CHECKS: &str = "diagnostics.checks";

const REPORT: &str = "diagnostics.report";

const BUG: &str = "diagnostics.bug";

const IDEA: &str = "diagnostics.idea";

const QUESTION: &str = "diagnostics.question";

pub(super) fn page() -> Page {
    let body = Body::Drawn(|view, _, _, cx| view.render_diagnostics(cx));
    let icon = PageIcon::Named(IconName::Bulb);
    Page::new(
        Section::Diagnostics,
        Group::Flux,
        tr("Diagnostics"),
        icon,
        body,
    )
    .lead(tr(
        "Whether what Flux works with is in order, and the facts for a bug report.",
    ))
    .extras(|_, _, _| extras())
}

fn extras() -> Vec<Extra> {
    vec![
        Extra::new(CHECKS, tr("Settings file"))
            .hint(tr(
                "Whether what Flux works with is in order, and the facts for a bug report.",
            ))
            .words(tr("json settings.json")),
        Extra::new(CHECKS, tr("Check Everything")).words(tr("git network check")),
        Extra::new(REPORT, tr("Facts for a report"))
            .hint(tr("The version, the system, the agents and the plugins")),
        Extra::new(REPORT, tr("Flux's log"))
            .hint(tr("For a report, with the crash reports"))
            .words(tr("log crash")),
        Extra::new(BUG, tr("Report a Bug…"))
            .hint(tr("A form on GitHub"))
            .words(tr("issue feedback")),
        Extra::new(IDEA, tr("Suggest a Feature…")).hint(tr("What to improve or add")),
        Extra::new(QUESTION, tr("Ask a Question…"))
            .hint(tr("How something works"))
            .words(tr("help keys")),
    ]
}

impl SettingsView {
    fn render_diagnostics(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let ui = Theme::ui(cx);
        let busy = self.checks.git().1 || catalog::is_loading(cx);
        let ask = match busy {
            true => link("diagnostics-check", tr("Checking…"), ui).cursor_default(),
            false => link("diagnostics-check", tr("Check Everything"), ui)
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.check_everything(cx))),
        };
        let checks: Vec<Line> = self
            .checks_shown(cx)
            .into_iter()
            .map(|check| self.check_line(check, cx))
            .collect();
        column()
            .child(
                Part::new(tr("State")).side(ask).child(
                    div()
                        .relative()
                        .w_full()
                        .child(place(CHECKS))
                        .child(card(checks, ui)),
                ),
            )
            .child(self.render_report(cx))
            .child(Part::new(tr("Feedback")).child(card(feedback_lines(ui), ui)))
            .into_any_element()
    }

    /// Everything the page looks at; of the agents, those that are on.
    fn checks_shown(&self, cx: &Context<Self>) -> Vec<Check> {
        let agents = agent_registry::enabled_factories(cx)
            .into_iter()
            .map(|factory| Check::Agent(factory.descriptor().id.as_str().to_string()));
        [Check::SettingsFile, Check::Catalog, Check::Git]
            .into_iter()
            .chain(agents)
            .chain([Check::LanguageServers])
            .collect()
    }

    /// A check's name, what it says, and the way to put it right.
    fn check_line(&self, check: Check, cx: &Context<Self>) -> Line {
        let ui = Theme::ui(cx);
        let finding = self.finding(&check, cx);
        let name = match &check {
            Check::SettingsFile => tr("Settings file").to_string(),
            Check::Catalog => tr("Network and the plugin catalog").to_string(),
            Check::Git => "Git".to_string(),
            Check::Agent(id) => agent_registry::factory(id, cx)
                .map_or_else(|| id.clone(), |agent| agent.descriptor().cli_label.clone()),
            Check::LanguageServers => tr("Language servers").to_string(),
        };
        let wrong = matches!(finding, Finding::Attention(_) | Finding::Broken(_));
        let page = match &check {
            Check::Agent(id) if wrong => Some(Section::Agent(id.clone().into())),
            Check::LanguageServers if wrong => Some(Section::LanguageServers),
            _ => None,
        };
        let id = SharedString::from(format!("diagnostics-open-{name}"));
        let open = ui::text_button(id, tr("Open"), false, ui);
        let open = match (page, &check) {
            (Some(page), _) => Some(open.on_click(cx.listener(
                move |this, _: &ClickEvent, window, cx| this.go(page.clone(), None, window, cx),
            ))),
            (None, Check::SettingsFile) => Some(open.on_click(
                cx.listener(|this, _: &ClickEvent, window, cx| this.open_settings_file(window, cx)),
            )),
            _ => None,
        };
        Line::new(name).control(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(finding_words(&finding, ui))
                .children(open),
        )
    }

    fn finding(&self, check: &Check, cx: &Context<Self>) -> Finding {
        match check {
            Check::SettingsFile => diagnostics::settings_file(settings::file_error(cx).as_ref()),
            Check::Catalog => diagnostics::catalog(
                catalog::is_loading(cx),
                catalog::is_fresh(cx),
                catalog::error(cx).as_ref().map(|error| error.as_ref()),
            ),
            Check::Git => {
                let (version, asking) = self.checks.git();
                let repository = self
                    .workspace
                    .upgrade()
                    .is_some_and(|workspace| !workspace.read(cx).git().read(cx).repos().is_empty());
                diagnostics::git(version, asking, repository)
            }
            Check::Agent(id) => {
                let state = self.claude.read(cx).agent_state(id);
                diagnostics::agent(state.map(|state| &state.cli))
            }
            Check::LanguageServers => {
                let line = self
                    .store
                    .upgrade()
                    .and_then(|servers| servers.read(cx).status(None));
                diagnostics::servers(line.as_ref())
            }
        }
    }

    /// Asks anew what can be asked: Git, the catalog, the agents' programs.
    fn check_everything(&mut self, cx: &mut Context<Self>) {
        let round = self.checks.begin();
        let version = cx.background_spawn(async move {
            GitCommand::new(&std::env::temp_dir())
                .arg("--version")
                .output_string()
                .map_err(|error| error.to_string())
        });
        cx.spawn(async move |this, cx| {
            let output = version.await;
            this.update(cx, |this, cx| {
                this.checks.heard_git(round, output);
                cx.notify();
            })
            .ok();
        })
        .detach();
        catalog::fetch(cx).detach();
        self.claude.update(cx, |agents, cx| agents.check(cx));
        cx.notify();
    }

    /// The facts exactly as Copy and the bug form give them, the log and the crash reports.
    fn render_report(&mut self, cx: &mut Context<Self>) -> Part {
        let ui = Theme::ui(cx);
        let facts = feedback::system_info_with(&self.plugins, &self.claude, cx).to_text();
        let text = div()
            .w_full()
            .px(px(13.))
            .py(px(11.))
            .font_family(theme::code_font())
            .text_size(px(theme::TEXT_SM))
            .line_height(gpui::relative(1.6))
            .text_color(ui.text_soft)
            .children(facts.lines().map(|line| div().child(line.to_string())))
            .into_any_element();
        let copy = ui::copy_text_button("diagnostics-copy", &self.about_copied, tr("Copy"), ui)
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(facts.clone()));
                this.about_copied.now(cx);
            }));
        let show = match cfg!(windows) {
            true => tr("Show Log in Explorer"),
            false => tr("Show Log in Finder"),
        };
        let show = ui::text_icon_button("diagnostics-log", IconName::FolderOpen, show, ui)
            .on_click(|_, window, cx| window.dispatch_action(Box::new(log::ShowLog), cx));
        Part::new(tr("Facts for a report"))
            .child(
                div()
                    .relative()
                    .w_full()
                    .child(place(REPORT))
                    .child(card([text], ui)),
            )
            .child(div().flex().gap_2().child(copy).child(show))
            .children(self.render_crashes(ui))
    }

    /// The crash reports kept beside the log: how many, and the last one.
    fn render_crashes(&mut self, ui: UiColors) -> Option<Div> {
        let crashes = self.crashes.get_or_insert_with(log::kept_crashes);
        let (time, last) = crashes.first().cloned()?;
        let count = trn(crashes.len(), "{n} crash report", "{n} crash reports");
        let file = last.clone();
        let show = match cfg!(windows) {
            true => tr("Show in Explorer"),
            false => tr("Show in Finder"),
        };
        let show = ui::text_button("diagnostics-crash-file", show, false, ui).on_click(
            move |_, window, cx| {
                window.dispatch_action(Box::new(RevealCrash { file: file.clone() }), cx)
            },
        );
        let report = ui::text_button("diagnostics-crash", tr("Report a Bug…"), false, ui).on_click(
            move |_, window, cx| {
                window.dispatch_action(Box::new(ReportCrash { file: last.clone() }), cx)
            },
        );
        let line = Line::new(count)
            .hint(trf("The last one: {0}", &[&local_time(time)]))
            .control(div().flex().gap_2().child(show).child(report));
        Some(card([line], ui))
    }
}

/// The state in words, its color in a dot: words alone tell it too.
fn finding_words(finding: &Finding, ui: UiColors) -> Div {
    let (text, color, words): (String, Hsla, Hsla) = match finding {
        Finding::Unknown => (tr("Not checked yet").to_string(), ui.dim, ui.text_muted),
        Finding::Checking => (tr("Checking…").to_string(), ui.accent, ui.text_muted),
        Finding::Good(text) => (text.clone(), ui.success, ui.success),
        Finding::Attention(text) => (text.clone(), ui.warning, ui.warning),
        Finding::Broken(text) => (text.clone(), ui.error, ui.error),
    };
    div()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(theme::TEXT_SM))
        .text_color(words)
        .child(div().flex_none().size(px(7.)).rounded_full().bg(color))
        .child(div().min_w_0().truncate().child(text))
}

/// "December 24, 2026, 13:28", by the local clock.
fn local_time(time: SystemTime) -> String {
    let seconds = time
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs() as i64);
    let local = seconds + i64::from(flux_platform::time::local_utc_offset(seconds));
    let (year, month, day, hour, minute, _) = flux_platform::time::civil(local);
    let date = updates::release_date(&format!("{year}-{month}-{day}"));
    format!("{date}, {hour:02}:{minute:02}")
}

fn feedback_lines(ui: UiColors) -> [Line; 3] {
    let open = |id: &'static str| ui::text_button(id, tr("Open"), false, ui);
    [
        Line::new(tr("Report a Bug…"))
            .hint(tr(
                "A form on GitHub, with the version, the system and the plugins filled in",
            ))
            .place(BUG)
            .control(open("diagnostics-bug").on_click(|_, _, cx| feedback::report_bug(None, cx))),
        Line::new(tr("Suggest a Feature…"))
            .hint(tr("What to improve or add"))
            .place(IDEA)
            .control(
                open("diagnostics-idea").on_click(|_, window: &mut Window, cx| {
                    window.dispatch_action(Box::new(feedback::SuggestFeature), cx)
                }),
            ),
        Line::new(tr("Ask a Question…"))
            .hint(tr("How something works"))
            .place(QUESTION)
            .control(
                open("diagnostics-question").on_click(|_, window: &mut Window, cx| {
                    window.dispatch_action(Box::new(feedback::AskQuestion), cx)
                }),
            ),
    ]
}
