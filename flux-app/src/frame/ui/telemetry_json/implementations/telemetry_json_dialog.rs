use flux_base::telemetry::{self, BlockReason, Channel, TelemetryMode, TelemetryStatus};
use gpui::prelude::*;
use gpui::{
    App, ClickEvent, ClipboardItem, Context, DismissEvent, Div, EventEmitter, FocusHandle,
    Focusable, FontWeight, KeyDownEvent, Render, ScrollHandle, Window, div, px,
};

use crate::base::components::{self as ui, NoticeKind, RADIUS_MD, RADIUS_XL};
use crate::base::icons::{IconName, icon};
use crate::base::theme::{self, Theme, UiColors};
use crate::frame::ui::telemetry_json::TelemetryJsonDialog;
use crate::i18n::{file_size, tr};
use crate::workspace::Workspace;

const WIDTH: f32 = 620.;
const HEIGHT: f32 = 500.;
const HEADER: f32 = 46.;

/// Opens the telemetry JSON modal over Settings (or as a standalone dialog).
pub(crate) fn open_telemetry_json(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    workspace.open_over_dialog(window, cx, |_, cx| TelemetryJsonDialog::new(cx));
}

/// Returns the live telemetry status, honoring scenario overrides when built with `scenario`.
pub(crate) fn effective_status(cx: &App) -> TelemetryStatus {
    #[cfg(feature = "scenario")]
    if let Some(mock) = scenario_status() {
        return mock;
    }
    telemetry::status(cx)
}

/// Explains why outbound telemetry is blocked by the Anti-Junk layers.
fn block_reason_detail(reason: Option<BlockReason>) -> &'static str {
    match reason {
        Some(BlockReason::DebugBuild) => tr(
            "Running a local debug build (debug_assertions). Telemetry never leaves your machine in development builds.",
        ),
        Some(BlockReason::ScenarioMode) => tr(
            "Running in automated UI scenario mode. Outbound telemetry is always blocked in tests and scenarios.",
        ),
        Some(BlockReason::CiEnv) => tr(
            "Detected a CI environment variable. Outbound telemetry is automatically disabled on CI runners.",
        ),
        Some(BlockReason::DoNotTrack) => tr(
            "Detected DO_NOT_TRACK=1 in the environment. Flux respects this signal and blocks telemetry.",
        ),
        Some(BlockReason::NoTelemetryEnv) => {
            tr("Detected FLUX_NO_TELEMETRY in the environment. Outbound telemetry is disabled.")
        }
        Some(BlockReason::CustomProfile) => tr(
            "Running with a custom profile (FLUX_PROFILE, FLUX_CONFIG_DIR, FLUX_SETTINGS_FILE, or --profile). Outbound telemetry is blocked for isolated profiles.",
        ),
        Some(BlockReason::TempOrPlaygroundPath) => tr(
            "Running from a temporary or playground path. Outbound telemetry is blocked outside standard installs.",
        ),
        Some(BlockReason::NoReleaseUrl) | None => tr(
            "This build has no release telemetry endpoint compiled in. Outbound delivery is disabled by Anti-Junk.",
        ),
    }
}

fn parse_payload(raw: &str) -> (String, Option<u64>, Option<String>) {
    match serde_json::from_str::<serde_json::Value>(raw) {
        Ok(value) => {
            let schema_version = value.get("schema_version").and_then(|v| v.as_u64());
            let channel = value
                .get("channel")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            let pretty = serde_json::to_string_pretty(&value).unwrap_or_else(|_| raw.to_string());
            (pretty, schema_version, channel)
        }
        Err(_) => (raw.to_string(), None, None),
    }
}

fn channel_label(channel: Option<Channel>) -> Option<&'static str> {
    match channel {
        Some(Channel::Beta) => Some("beta"),
        Some(Channel::Stable) => Some("stable"),
        None => None,
    }
}

fn header_badge_text(
    schema_version: Option<u64>,
    payload_channel: Option<&str>,
    status_channel: Option<Channel>,
    bytes: usize,
) -> String {
    let mut parts = Vec::with_capacity(3);
    if let Some(version) = schema_version {
        parts.push(format!("v{version}"));
    }
    if let Some(channel) = payload_channel.or_else(|| channel_label(status_channel)) {
        parts.push(channel.to_string());
    }
    parts.push(file_size(bytes as u64));
    parts.join(" · ")
}

impl EventEmitter<DismissEvent> for TelemetryJsonDialog {}

impl Focusable for TelemetryJsonDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl TelemetryJsonDialog {
    pub(crate) fn new(cx: &mut Context<Self>) -> Self {
        let status = effective_status(cx);
        let parsed = status.last_sent_json.as_deref().map(parse_payload);
        let (pretty_json, payload_schema_version, payload_channel) = match parsed {
            Some((pretty, ver, ch)) => (Some(pretty), ver, ch),
            None => (None, None, None),
        };
        Self {
            focus_handle: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            copied: ui::Copied::default(),
            status,
            pretty_json,
            payload_schema_version,
            payload_channel,
        }
    }

    fn is_blocked(&self) -> bool {
        matches!(
            self.status.mode,
            TelemetryMode::DevBlocked | TelemetryMode::SandboxBlocked
        )
    }

    fn render_header(&self, compact: bool, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let badge = self
            .pretty_json
            .as_ref()
            .filter(|_| !self.is_blocked())
            .map(|json| {
                let bytes = self.status.last_sent_bytes.unwrap_or(json.len());
                let text = header_badge_text(
                    self.payload_schema_version,
                    self.payload_channel.as_deref(),
                    self.status.channel,
                    bytes,
                );
                ui::badge(text, ui.accent)
            });
        div()
            .flex_none()
            .h(px(if compact { 36. } else { HEADER }))
            .px(px(if compact { 8. } else { 16. }))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded_t(px(RADIUS_XL))
            .bg(ui.island)
            .border_b_1()
            .border_color(ui.divider)
            .child(icon(IconName::Shield, ui.accent).size(px(16.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr("Last sent JSON")),
            )
            .children(badge)
            .child(
                ui::icon_button("close-telemetry-json", IconName::Close, ui)
                    .tooltip(ui::tooltip(tr("Close"), None))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
            )
    }

    fn render_body(&self, compact: bool, ui: UiColors) -> impl IntoElement {
        if self.is_blocked() {
            return div()
                .id("telemetry-json-empty-scroll")
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .min_h_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .child(render_blocked_state(self.status.block_reason, ui)),
                )
                .into_any_element();
        }
        let Some(json) = &self.pretty_json else {
            let (title, body) = empty_state_copy(self.status.mode);
            return div()
                .id("telemetry-json-empty-scroll")
                .flex_1()
                .min_h_0()
                .w_full()
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .child(
                    div()
                        .w_full()
                        .min_w_0()
                        .min_h_full()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .child(
                            ui::empty_state(IconName::Shield, title, body, ui)
                                .w_full()
                                .min_w_0(),
                        ),
                )
                .into_any_element();
        };
        div()
            .flex_1()
            .min_h_0()
            .id("telemetry-json-scroll")
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .flex()
            .flex_col()
            .when(compact, |body| body.gap_1().px_2().py_1())
            .when(!compact, |body| body.gap_3().p_4())
            .child(ui::notice(
                NoticeKind::Info,
                tr(
                    "This exact payload was sent to the telemetry endpoint. Every field is a typed enum or coarse bucket — no source code, prompts, paths or IP addresses.",
                ),
                ui,
            ).flex_none().when(compact, |notice| notice.p_1()))
            .child(ui::section_label(
                "POST /v1/events · application/json (gzip)",
                ui,
            ).flex_none())
            .child(
                div()
                    .flex_none()
                    .min_h(px(110.))
                    .rounded(px(RADIUS_MD))
                    .border_1()
                    .border_color(ui.divider)
                    .bg(ui.editor)
                    .p(px(if compact {4.} else {12.}))
                    .font_family(theme::code_font())
                    .text_size(px(theme::TEXT_SM))
                    .line_height(gpui::relative(1.5))
                    .text_color(ui.text_soft)
                    .children(json.lines().map(|line| div().child(line.to_string()))),
            )
            .into_any_element()
    }

    fn render_footer(&self, compact: bool, ui: UiColors, cx: &mut Context<Self>) -> Div {
        let copy = (!self.is_blocked())
            .then(|| self.pretty_json.clone())
            .flatten()
            .map(|json| {
                ui::copy_text_button("telemetry-json-copy", &self.copied, tr("Copy JSON"), ui)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(json.clone()));
                        this.copied.now(cx);
                    }))
            });
        div()
            .flex_none()
            .px_4()
            .py(px(if compact { 4. } else { 12. }))
            .flex()
            .items_center()
            .gap_2()
            .border_t_1()
            .border_color(ui.divider)
            .bg(ui.island)
            .rounded_b(px(RADIUS_XL))
            .children(copy)
            .child(div().flex_1())
            .child(
                ui::primary_button("telemetry-json-close", tr("Close"), true, ui)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
            )
    }
}

fn empty_state_copy(mode: TelemetryMode) -> (&'static str, &'static str) {
    match mode {
        TelemetryMode::Disabled => (
            tr("Usage sharing is turned off"),
            tr(
                "Nothing is queued or sent while usage sharing is disabled. Turn on “Share data with Flux” in Settings to send anonymous counters.",
            ),
        ),
        _ => (
            tr("Nothing has been sent yet"),
            tr(
                "Batches are flushed every 2 minutes during active use. Once the first anonymous payload is sent, its full JSON appears here.",
            ),
        ),
    }
}

fn render_blocked_state(reason: Option<BlockReason>, ui: UiColors) -> Div {
    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .px_6()
        .py_6()
        .text_center()
        .child(
            div()
                .size(px(44.))
                .rounded(px(ui::RADIUS_MD))
                .bg(UiColors::tint(ui.warning, 0.14))
                .border_1()
                .border_color(UiColors::tint(ui.warning, 0.3))
                .flex()
                .items_center()
                .justify_center()
                .child(icon(IconName::Shield, ui.warning).size(px(22.))),
        )
        .child(
            div()
                .w_full()
                .max_w(px(380.))
                .text_size(px(theme::TEXT_MD))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ui.foreground)
                .child(tr("Blocked by Anti-Junk guard")),
        )
        .child(
            div()
                .w_full()
                .max_w(px(400.))
                .text_size(px(theme::TEXT_SM))
                .text_color(ui.text_muted)
                .child(block_reason_detail(reason)),
        )
}

impl Render for TelemetryJsonDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = Theme::ui(cx);
        let width = (f32::from(window.viewport_size().width) - 16.).clamp(300., WIDTH);
        let compact = window.viewport_size().height < px(380.);
        ui::window(ui)
            .track_focus(&self.focus_handle)
            .w(px(width))
            .h(px(ui::dialog_height(HEIGHT, window)))
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    cx.emit(DismissEvent);
                }
            }))
            .child(self.render_header(compact, ui, cx))
            .child(self.render_body(compact, ui))
            .child(self.render_footer(compact, ui, cx))
    }
}

#[cfg(feature = "scenario")]
fn scenario_status() -> Option<TelemetryStatus> {
    let mode = std::env::var("FLUX_SCENARIO_TELEMETRY_JSON").ok()?;
    match mode.trim() {
        "sample" => Some(TelemetryStatus {
            mode: TelemetryMode::Active,
            channel: Some(Channel::Stable),
            install_id: Some("9a4e7c21-6f8a-4d19-9e3c-11048b9f2a01".into()),
            short_install_id: Some("flx-9a4e-7c21".into()),
            last_sent_at: Some(1_798_555_425),
            last_sent_bytes: Some(1428),
            last_sent_json: Some(SCENARIO_SAMPLE_JSON.into()),
            block_reason: None,
        }),
        "empty" => Some(TelemetryStatus {
            mode: TelemetryMode::Active,
            channel: Some(Channel::Stable),
            install_id: Some("9a4e7c21-6f8a-4d19-9e3c-11048b9f2a01".into()),
            short_install_id: Some("flx-9a4e-7c21".into()),
            last_sent_at: None,
            last_sent_bytes: None,
            last_sent_json: None,
            block_reason: None,
        }),
        "disabled" => Some(TelemetryStatus {
            mode: TelemetryMode::Disabled,
            channel: Some(Channel::Stable),
            install_id: Some("9a4e7c21-6f8a-4d19-9e3c-11048b9f2a01".into()),
            short_install_id: Some("flx-9a4e-7c21".into()),
            last_sent_at: None,
            last_sent_bytes: None,
            last_sent_json: None,
            block_reason: None,
        }),
        "dev" => Some(TelemetryStatus {
            mode: TelemetryMode::DevBlocked,
            channel: None,
            install_id: Some("9a4e7c21-6f8a-4d19-9e3c-11048b9f2a01".into()),
            short_install_id: Some("flx-9a4e-7c21".into()),
            last_sent_at: None,
            last_sent_bytes: None,
            last_sent_json: None,
            block_reason: Some(BlockReason::DebugBuild),
        }),
        "dnt" => Some(TelemetryStatus {
            mode: TelemetryMode::SandboxBlocked,
            channel: Some(Channel::Beta),
            install_id: Some("9a4e7c21-6f8a-4d19-9e3c-11048b9f2a01".into()),
            short_install_id: Some("flx-9a4e-7c21".into()),
            last_sent_at: None,
            last_sent_bytes: None,
            last_sent_json: None,
            block_reason: Some(BlockReason::DoNotTrack),
        }),
        "custom_profile" => Some(TelemetryStatus {
            mode: TelemetryMode::SandboxBlocked,
            channel: Some(Channel::Beta),
            install_id: Some("9a4e7c21-6f8a-4d19-9e3c-11048b9f2a01".into()),
            short_install_id: Some("flx-9a4e-7c21".into()),
            last_sent_at: None,
            last_sent_bytes: None,
            last_sent_json: None,
            block_reason: Some(BlockReason::CustomProfile),
        }),
        "yesterday" => Some(TelemetryStatus {
            mode: TelemetryMode::Active,
            channel: Some(Channel::Beta),
            install_id: Some("9a4e7c21-6f8a-4d19-9e3c-11048b9f2a01".into()),
            short_install_id: Some("flx-9a4e-7c21".into()),
            last_sent_at: Some(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_secs().saturating_sub(86_400)),
            ),
            last_sent_bytes: Some(1428),
            last_sent_json: Some(SCENARIO_SAMPLE_JSON.into()),
            block_reason: None,
        }),
        _ => None,
    }
}

#[cfg(feature = "scenario")]
const SCENARIO_SAMPLE_JSON: &str = r#"{"schema_version":2,"channel":"stable","batch_id":"b72e4c10-6f8a-4d19-9e3c-11048b9f2a01","install_id":"9a4e7c21-6f8a-4d19-9e3c-11048b9f2a01","app_version":"0.12.0-beta.1","os":"macos","arch":"aarch64","system_profile":{"os":"macos","os_major":"15","arch":"aarch64","ram_bucket":"24-32gb","cpu_cores_bucket":"10-12","display_scale":"2x","monitors_bucket":"2","ui_locale":"ru","ui_scale_bucket":"100%","theme_mode":"dark","tz_bucket":"UTC+3","install_source":"dmg"},"environment":{"has_claude_cli":true,"has_codex_cli":true,"has_agy_cli":true,"official_plugins":["flux.rust","flux.python","flux.remote"],"custom_plugins_bucket":"0","uses_proxy":false,"project_files_bucket":"1k-10k","concurrent_agents_max":"2"},"events":[{"at":1798555200,"kind":"session_start"},{"at":1798555201,"kind":"startup_ms_bucket","value":"300-700ms"},{"at":1798555260,"kind":"time_editor"},{"at":1798555320,"kind":"time_chat"}]}"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badge_uses_real_payload_version_and_channel() {
        let (_, ver, ch) = parse_payload(r#"{"schema_version":2,"channel":"beta","events":[]}"#);
        assert_eq!(ver, Some(2));
        assert_eq!(ch.as_deref(), Some("beta"));
        assert_eq!(
            header_badge_text(ver, ch.as_deref(), None, 1428),
            format!("v2 · beta · {}", file_size(1428))
        );
    }

    #[test]
    fn badge_omits_unknown_version_and_channel() {
        let (_, ver, ch) = parse_payload(r#"{"events":[]}"#);
        assert_eq!(ver, None);
        assert_eq!(ch, None);
        assert_eq!(
            header_badge_text(ver, ch.as_deref(), None, 512),
            file_size(512)
        );
        assert_eq!(
            header_badge_text(ver, ch.as_deref(), Some(Channel::Stable), 512),
            format!("stable · {}", file_size(512))
        );
    }

    #[test]
    fn custom_profile_and_empty_copy_match_actual_behavior() {
        let custom = block_reason_detail(Some(BlockReason::CustomProfile));
        assert!(!custom.contains("FLUX_STATE_DIR"), "{custom}");
        for expected in [
            "FLUX_PROFILE",
            "FLUX_CONFIG_DIR",
            "FLUX_SETTINGS_FILE",
            "--profile",
        ] {
            assert!(custom.contains(expected), "missing {expected} in {custom}");
        }
        let (_, active_body) = empty_state_copy(TelemetryMode::Active);
        assert!(active_body.contains("2 minutes") || active_body.contains("2 минуты"));
        assert!(!active_body.contains("15"));
        let (_, disabled_body) = empty_state_copy(TelemetryMode::Disabled);
        assert!(!disabled_body.contains("2 minutes") && !disabled_body.contains("2 минуты"));
    }
}
