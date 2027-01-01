//! Settings → System: the status in Flux, how projects open, the language, What's New, and transparent telemetry.

use std::time::{SystemTime, UNIX_EPOCH};

use flux_base::telemetry::{self, BlockReason, Channel, TelemetryMode, TelemetryStatus};
use gpui::prelude::*;
use gpui::{AnyElement, App, ClickEvent, ClipboardItem, Context, Div, Window, div, px};

use crate::app::updates;

use crate::base::components::{self as ui, NoticeKind};
use crate::base::icons::{IconName, icon};
use crate::base::params::{
    Choice, Control, Extra, Line, Param, ParamList, Section as Part, card, column,
};
use crate::base::settings::{
    self, LanguageChoice, OpenProjectIn, ProjectSettings, WelcomeSettings,
};
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::appearance_settings::set_language;
use crate::frame::model::settings_view::{Group, Section};
use crate::frame::telemetry_json::{effective_status, open_telemetry_json};
use crate::frame::ui::membership;
use crate::frame::ui::settings_view::{Body, Page, PageIcon, SettingsView};
use crate::i18n::{self, Lang, file_size, tr, trf};

const TELEMETRY_ID_PLACE: &str = "privacy.install_id";
const TELEMETRY_JSON_PLACE: &str = "privacy.last_json";

pub(super) fn page() -> Page {
    let body = Body::Drawn(|view, _, window, cx| view.render_system(window, cx));
    let icon = PageIcon::Named(IconName::Settings);
    Page::new(
        Section::System,
        Group::Basics,
        tr("System Settings"),
        icon,
        body,
    )
    .lead("")
    .opened(|view, _, _, cx| view.refresh_telemetry_status(cx))
    .params(|_, _, cx| params(cx))
    .extras(|_, _, _| {
        vec![
            membership::extra(),
            Extra::new(TELEMETRY_ID_PLACE, tr("Installation ID"))
                .hint(tr("Anonymous random profile ID"))
                .words(tr("telemetry id exclude analytics")),
            Extra::new(TELEMETRY_JSON_PLACE, tr("View last JSON"))
                .hint(tr("Inspect the last sent telemetry payload"))
                .words(tr("telemetry json privacy payload")),
        ]
    })
}

fn core_params(cx: &App) -> Vec<Param> {
    let mut params = projects(cx);
    params.push(language_param(cx));
    params.push(
        Param::switch(
            "welcome.whats_new",
            tr("Show “What’s New”"),
            settings::welcome(cx).whats_new,
            WelcomeSettings::default().whats_new,
            |on, _, cx| settings::update_welcome(cx, |welcome| welcome.whats_new = on),
        )
        .heading(tr("After an update"))
        .hint(tr("Once, after a new version is installed."))
        .words(tr("news release version")),
    );
    params
}

fn params(cx: &App) -> Vec<Param> {
    let mut params = core_params(cx);
    params.push(
        Param::switch(
            "privacy.share_usage",
            tr("Share data with Flux"),
            settings::share_usage(cx),
            telemetry::default_share_usage(),
            |on, _, cx| settings::set_share_usage(on, cx),
        )
        .heading(tr("Usage data"))
        .hint(tr(
            "Only anonymous counters and coarse system specs — no code, prompts, paths or IP.",
        ))
        .words(tr("telemetry privacy analytics usage")),
    );
    params
}

fn projects(cx: &App) -> Vec<Param> {
    let projects = settings::projects(cx);
    let default = ProjectSettings::default();
    let places = vec![
        Choice::new(OpenProjectIn::NewWindow.key(), tr("New window")).detail(tr(
            "The project gets a window of its own; the open one stays as it is",
        )),
        Choice::new(OpenProjectIn::ThisWindow.key(), tr("This window")).detail(tr(
            "The open project closes, keeping its tabs for next time, and the new one takes its place",
        )),
        Choice::new(OpenProjectIn::Ask.key(), tr("Ask")).detail(tr(
            "Flux asks every time; “Don’t ask again” remembers the answer here",
        )),
    ];
    vec![
        Param::switch(
            "projects.reopen",
            tr("Reopen projects on startup"),
            projects.reopen,
            default.reopen,
            |on, _, cx| settings::update_projects(cx, |projects| projects.reopen = on),
        )
        .heading(tr("Projects"))
        .hint(tr(
            "Flux started from the Dock or the Finder opens the projects that were open when it quit.",
        ))
        .words(tr("startup restore session")),
        Param::new(
            "projects.open_in",
            tr("Open project in"),
            Control::Radio(places),
            projects.open_in.key(),
            default.open_in.key(),
            |value, _, cx| {
                if let Some(place) = value.as_str().and_then(OpenProjectIn::from_key) {
                    settings::update_projects(cx, |projects| projects.open_in = place);
                }
            },
        )
        .heading(tr("Projects"))
        .hint(tr("When the window already has another project."))
        .words(tr("window")),
    ]
}

/// The language of the interface, here and in the first run.
pub(crate) fn language_param(cx: &App) -> Param {
    let system = i18n::lang_name(i18n::system_lang());
    let languages = vec![
        Choice::new(LanguageChoice::System.key(), tr("System")).detail(trf("Now: {0}", &[&system])),
        Choice::new(LanguageChoice::English.key(), i18n::lang_name(Lang::En)),
        Choice::new(LanguageChoice::Russian.key(), i18n::lang_name(Lang::Ru)),
    ];
    Param::new(
        "appearance.language",
        tr("Interface language"),
        Control::Radio(languages),
        settings::appearance(cx).language.key(),
        LanguageChoice::default().key(),
        |value, _, cx| {
            if let Some(choice) = value.as_str().and_then(LanguageChoice::from_key) {
                set_language(choice, cx);
            }
        },
    )
    .heading(tr("Language"))
    .hint(tr(
        "Menus, windows and messages. Notifications already shown stay as they were.",
    ))
    // Whoever doesn't read the language of the interface looks for it in their own.
    .words("language english russian язык русский английский перевод")
}

impl SettingsView {
    pub(in crate::frame::ui::settings_view) fn refresh_telemetry_status(&mut self, cx: &App) {
        self.telemetry_status = Some(effective_status(cx));
    }

    fn render_system(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        #[cfg(feature = "scenario")]
        self.maybe_open_scenario_telemetry_modal(_window, cx);
        let ui = Theme::ui(cx);
        // `FLUX_LANG` wins over the choice made here.
        let pinned = i18n::override_lang().map(|(value, _)| {
            ui::notice(
                NoticeKind::Warning,
                trf(
                    "FLUX_LANG={0} sets the language of this run; the choice applies without it.",
                    &[&value],
                ),
                ui,
            )
        });
        let list = ParamList::new(core_params(cx));
        let list = match pinned {
            Some(notice) => list.under(tr("Language"), notice),
            None => list,
        };
        column()
            .child(self.membership.clone())
            .child(list)
            .child(self.render_telemetry_section(ui, cx))
            .into_any_element()
    }

    fn render_telemetry_section(&mut self, ui: UiColors, cx: &mut Context<Self>) -> Part {
        let status = self
            .telemetry_status
            .get_or_insert_with(|| effective_status(cx))
            .clone();
        let badge = status_badge(&status, ui);
        let rows = [
            self.telemetry_toggle_row(&status, ui, cx),
            self.telemetry_id_row(&status, ui, cx),
            self.telemetry_last_row(&status, ui, cx),
        ];
        Part::new(tr("Usage data"))
            .side(badge)
            .child(card(rows, ui))
    }

    fn telemetry_toggle_row(
        &self,
        status: &TelemetryStatus,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Line {
        let blocked = matches!(
            status.mode,
            TelemetryMode::DevBlocked | TelemetryMode::SandboxBlocked
        );
        let on = !blocked && matches!(status.mode, TelemetryMode::Active);
        let switch = ui::switch("telemetry-share-switch", on, ui);
        let control: AnyElement = if blocked {
            switch
                .opacity(ui::UNAVAILABLE_OPACITY)
                .cursor_default()
                .tooltip(ui::tooltip(
                    blocked_toggle_tooltip(status.block_reason),
                    None,
                ))
                .into_any_element()
        } else {
            switch
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    settings::set_share_usage(!on, cx);
                    this.refresh_telemetry_status(cx);
                    cx.notify();
                }))
                .into_any_element()
        };
        let hint = div()
            .flex()
            .flex_col()
            .gap_1p5()
            .child(tr(
                "Only anonymous counters and coarse system specs — no code, prompts, paths or IP.",
            ))
            .when(blocked, |box_| {
                box_.child(
                    div()
                        .text_color(ui.warning)
                        .child(blocked_toggle_hint(status.block_reason)),
                )
            })
            .child(privacy_tags(ui));
        Line::new(tr("Share data with Flux"))
            .place("privacy.share_usage")
            .hint(hint)
            .control(control)
    }

    fn telemetry_id_row(
        &self,
        status: &TelemetryStatus,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Line {
        let short_id = status.short_install_id.clone();
        let pill_text = short_id.clone().unwrap_or_else(|| "—".to_string());
        let pill = div()
            .flex_none()
            .h(px(ui::ICON_BUTTON_SIZE))
            .px_2()
            .flex()
            .items_center()
            .rounded(px(ui::RADIUS_XS))
            .border_1()
            .border_color(ui.input_border)
            .bg(ui.input_background)
            .font_family(theme::code_font())
            .text_size(px(theme::TEXT_SM))
            .text_color(if short_id.is_some() {
                ui.foreground
            } else {
                ui.text_muted
            })
            .child(pill_text);
        let copy =
            ui::copy_button("telemetry-copy-id", &self.telemetry_copied, ui).tooltip(ui::tooltip(
                tr("Copy short installation ID to exclude this machine on the stats server"),
                None,
            ));
        let copy = match short_id {
            Some(id) => ui::available(
                copy.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(id.clone()));
                    this.telemetry_copied.now(cx);
                })),
                true,
            ),
            None => ui::available(copy, false),
        };
        let reset = ui::icon_button("telemetry-reset-id", IconName::Refresh, ui)
            .tooltip(ui::tooltip(tr("Reset installation ID"), None))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                telemetry::reset_install_id(cx);
                this.telemetry_copied = ui::Copied::default();
                this.refresh_telemetry_status(cx);
                cx.notify();
            }));
        Line::new(tr("Installation ID"))
            .place(TELEMETRY_ID_PLACE)
            .hint(tr(
                "Anonymous random profile ID. Copy it to exclude your machine on the stats server.",
            ))
            .control(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_1p5()
                    .child(pill)
                    .child(copy)
                    .child(reset),
            )
    }

    fn telemetry_last_row(
        &self,
        status: &TelemetryStatus,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Line {
        let workspace = self.workspace.clone();
        let button = ui::text_icon_button(
            "telemetry-view-json",
            IconName::Eye,
            tr("View last JSON"),
            ui,
        )
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.refresh_telemetry_status(cx);
            if let Some(ws) = workspace.upgrade() {
                ws.update(cx, |ws, cx| open_telemetry_json(ws, window, cx));
            }
        }));
        Line::new(tr("Last sent payload"))
            .place(TELEMETRY_JSON_PLACE)
            .hint(last_sent_hint(status))
            .control(button)
    }

    #[cfg(feature = "scenario")]
    fn maybe_open_scenario_telemetry_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.telemetry_modal_opened {
            return;
        }
        let wanted = std::env::var("FLUX_SCENARIO_TELEMETRY_MODAL")
            .ok()
            .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
        if !wanted {
            return;
        }
        self.telemetry_modal_opened = true;
        let workspace = self.workspace.clone();
        window.defer(cx, move |window, cx| {
            if let Some(ws) = workspace.upgrade() {
                ws.update(cx, |ws, cx| open_telemetry_json(ws, window, cx));
            }
        });
    }
}

fn status_badge(status: &TelemetryStatus, ui: UiColors) -> Div {
    match status.mode {
        TelemetryMode::Active => {
            let label = match status.channel {
                Some(Channel::Beta) => trf("Enabled · {0}", &[&"beta"]),
                Some(Channel::Stable) => trf("Enabled · {0}", &[&"stable"]),
                None => tr("Enabled").to_string(),
            };
            ui::badge(label, ui.success)
        }
        TelemetryMode::Disabled => ui::badge(tr("Disabled"), ui.text_muted),
        TelemetryMode::DevBlocked | TelemetryMode::SandboxBlocked => {
            ui::badge(blocked_badge_label(status.block_reason), ui.warning)
        }
    }
}

fn blocked_badge_label(reason: Option<BlockReason>) -> &'static str {
    match reason {
        Some(BlockReason::DoNotTrack) => "DO_NOT_TRACK",
        Some(BlockReason::NoTelemetryEnv) => "FLUX_NO_TELEMETRY",
        Some(BlockReason::CustomProfile) => tr("Custom profile"),
        Some(BlockReason::CiEnv) => "CI",
        Some(BlockReason::ScenarioMode) => tr("Scenario"),
        Some(BlockReason::TempOrPlaygroundPath) => tr("Temporary path"),
        Some(BlockReason::DebugBuild | BlockReason::NoReleaseUrl) | None => tr("Dev / Anti-Junk"),
    }
}

fn blocked_toggle_tooltip(reason: Option<BlockReason>) -> &'static str {
    match reason {
        Some(BlockReason::DoNotTrack) => {
            tr("Blocked by DO_NOT_TRACK=1 in the environment — nothing is sent.")
        }
        Some(BlockReason::NoTelemetryEnv) => {
            tr("Blocked by FLUX_NO_TELEMETRY=1 in the environment — nothing is sent.")
        }
        Some(BlockReason::CustomProfile) => tr(
            "Disabled for custom profiles (FLUX_PROFILE, FLUX_CONFIG_DIR, FLUX_SETTINGS_FILE, or --profile) — nothing is sent.",
        ),
        Some(BlockReason::CiEnv) => tr("Disabled in CI environments — nothing is sent."),
        Some(BlockReason::ScenarioMode) => {
            tr("Disabled in automated scenario mode — nothing is sent.")
        }
        Some(BlockReason::TempOrPlaygroundPath) => {
            tr("Disabled when running from a temporary or playground folder — nothing is sent.")
        }
        Some(BlockReason::DebugBuild | BlockReason::NoReleaseUrl) | None => {
            tr("Disabled in local, CI, and test builds — nothing is sent.")
        }
    }
}

fn blocked_toggle_hint(reason: Option<BlockReason>) -> &'static str {
    match reason {
        Some(BlockReason::DebugBuild | BlockReason::NoReleaseUrl) | None => {
            tr("Outbound delivery is disabled in local, CI, and scenario builds.")
        }
        _ => blocked_toggle_tooltip(reason),
    }
}

fn blocked_last_sent_hint(reason: Option<BlockReason>) -> &'static str {
    match reason {
        Some(BlockReason::DoNotTrack) => {
            tr("Blocked by DO_NOT_TRACK=1 — outbound delivery is disabled.")
        }
        Some(BlockReason::NoTelemetryEnv) => {
            tr("Blocked by FLUX_NO_TELEMETRY=1 — outbound delivery is disabled.")
        }
        Some(BlockReason::CustomProfile) => tr("Custom profile — outbound delivery is blocked."),
        Some(BlockReason::CiEnv) => tr("CI environment — outbound delivery is blocked."),
        Some(BlockReason::ScenarioMode) => {
            tr("Automated scenario mode — outbound delivery is blocked.")
        }
        Some(BlockReason::TempOrPlaygroundPath) => {
            tr("Temporary or playground path — outbound delivery is blocked.")
        }
        Some(BlockReason::DebugBuild | BlockReason::NoReleaseUrl) | None => {
            tr("Local or test build — outbound delivery is blocked.")
        }
    }
}

fn privacy_tags(ui: UiColors) -> Div {
    let tags = [
        tr("No code or prompts"),
        tr("No paths"),
        tr("No IP address"),
    ];
    div()
        .flex()
        .flex_wrap()
        .gap_1p5()
        .children(tags.into_iter().map(|label| {
            div()
                .flex_none()
                .h(px(20.))
                .px_1p5()
                .flex()
                .items_center()
                .gap_1()
                .rounded(px(ui::RADIUS_XS))
                .bg(ui.pressed)
                .text_size(px(theme::TEXT_XS))
                .text_color(ui.text_soft)
                .child(icon(IconName::Check, ui.success).size(px(11.)))
                .child(label)
        }))
}

fn last_sent_hint(status: &TelemetryStatus) -> gpui::SharedString {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    last_sent_hint_at(status, now)
}

fn last_sent_hint_at(status: &TelemetryStatus, now_secs: u64) -> gpui::SharedString {
    match status.mode {
        TelemetryMode::DevBlocked | TelemetryMode::SandboxBlocked => {
            blocked_last_sent_hint(status.block_reason).into()
        }
        TelemetryMode::Disabled => {
            tr("Usage sharing is turned off — nothing is queued or sent.").into()
        }
        TelemetryMode::Active => match &status.last_sent_json {
            Some(raw) => {
                let bytes = status.last_sent_bytes.unwrap_or(raw.len());
                let size = file_size(bytes as u64);
                match status.last_sent_at {
                    Some(ts) => format_sent_at(ts, now_secs, &size).into(),
                    None => trf("Last payload saved · {0}", &[&size]).into(),
                }
            }
            None => tr("Nothing has been sent yet.").into(),
        },
    }
}

fn format_sent_at(unix_secs: u64, now_secs: u64, size: &str) -> String {
    let local_civil = |secs: u64| {
        let s = secs as i64;
        let local = s + i64::from(flux_platform::time::local_utc_offset(s));
        flux_platform::time::civil(local)
    };
    let (year, month, day, hour, minute, _) = local_civil(unix_secs);
    let (now_year, now_month, now_day, ..) = local_civil(now_secs);
    let time = format!("{hour:02}:{minute:02}");
    if (year, month, day) == (now_year, now_month, now_day) {
        trf("Sent at {0} · {1}", &[&time, &size])
    } else {
        let date = updates::release_date(&format!("{year}-{month}-{day}"));
        trf("Sent on {0} at {1} · {2}", &[&date, &time, &size])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sent_timestamp_includes_date_when_not_today() {
        let now = 1_798_555_425;
        let today = format_sent_at(now - 60, now, "1.4 KB");
        assert!(today.contains("1.4 KB"), "{today}");
        assert!(!today.contains("2026"), "{today}");

        let yesterday = format_sent_at(now - 86_400, now, "1.4 KB");
        assert!(yesterday.contains("2026"), "{yesterday}");
        assert!(yesterday.contains("1.4 KB"), "{yesterday}");
    }

    #[test]
    fn block_reason_labels_name_real_cause() {
        assert_eq!(
            blocked_badge_label(Some(BlockReason::DoNotTrack)),
            "DO_NOT_TRACK"
        );
        assert_eq!(
            blocked_badge_label(Some(BlockReason::NoTelemetryEnv)),
            "FLUX_NO_TELEMETRY"
        );
        assert!(blocked_last_sent_hint(Some(BlockReason::DoNotTrack)).contains("DO_NOT_TRACK=1"));
        assert!(
            blocked_last_sent_hint(Some(BlockReason::NoTelemetryEnv))
                .contains("FLUX_NO_TELEMETRY=1")
        );
        assert!(blocked_toggle_tooltip(Some(BlockReason::CustomProfile)).contains("FLUX_PROFILE"));
        assert!(
            !blocked_toggle_tooltip(Some(BlockReason::CustomProfile)).contains("FLUX_STATE_DIR")
        );
    }
}
