//! Visual classification and accessible color surfaces for user messages and inter-agent mail.

use std::borrow::Cow;

use flux_agent::session::{AgentSender, UserEntry};
use gpui::Hsla;

use crate::model::session::SUBAGENT_CONTEXT;
use crate::model::transcript::MessageTone;
use flux_base::theme::UiColors;

const REPLY_PREFIX: &str = "[Reply from subagent \"";
const PARENT_TASK_PREFIX: &str = "[Task from parent agent \"";
const PARENT_FOLLOWUP_PREFIX: &str = "[Follow-up from parent agent \"";
const SESSION_MARKER: &str = "\" (session ";

/// Classifies a transcript `UserEntry` by visual speaker role and strips internal mailbox wire
/// headers so neither live nor legacy history entries protrude raw system routing lines or add
/// sender-name headings.
pub(crate) fn classify_user_message(user: &UserEntry) -> (MessageTone, Cow<'_, str>) {
    match &user.sender {
        Some(AgentSender::Subagent(_)) => (
            MessageTone::SubagentReply,
            strip_batched_reply_headers(&user.text),
        ),
        Some(AgentSender::Parent(_)) => (
            MessageTone::ParentTask,
            strip_parent_envelope(&user.text).unwrap_or(Cow::Borrowed(user.text.trim())),
        ),
        None => {
            if let Some(body) = strip_reply_envelope(&user.text) {
                (MessageTone::SubagentReply, body)
            } else if let Some(body) = strip_parent_envelope(&user.text) {
                (MessageTone::ParentTask, body)
            } else {
                (MessageTone::User, Cow::Borrowed(user.text.as_str()))
            }
        }
    }
}

/// Returns `(background, border)` tints for a conversation message bubble/card, derived purely
/// from theme tokens so user messages, subagent replies, and the lead agent's plain-canvas answers
/// are visually distinct in every theme and custom accent while keeping WCAG AA text contrast.
pub(crate) fn message_surface_colors(tone: MessageTone, ui: UiColors) -> (Hsla, Hsla) {
    let dark = ui.editor.l < 0.5;
    let (hue, bg_alpha, border_alpha) = match tone {
        MessageTone::User => (
            ui.accent,
            if dark { 0.20 } else { 0.13 },
            if dark { 0.34 } else { 0.26 },
        ),
        MessageTone::SubagentReply => (
            distinct_hue(ui.accent, ui.violet, ui.teal),
            if dark { 0.18 } else { 0.12 },
            if dark { 0.34 } else { 0.26 },
        ),
        MessageTone::ParentTask => (
            distinct_hue(ui.accent, ui.teal, ui.amber),
            if dark { 0.16 } else { 0.11 },
            if dark { 0.30 } else { 0.24 },
        ),
    };
    (
        UiColors::tint(hue, bg_alpha),
        UiColors::tint(hue, border_alpha),
    )
}

/// Accessible label/icon accent color for a mailbox card header, echoing the tone's beta 6 tint
/// while guaranteeing at least 4.5:1 WCAG AA contrast against the blended card surface.
pub(crate) fn message_label_color(tone: MessageTone, ui: UiColors) -> Hsla {
    let (tint, _) = message_surface_colors(tone, ui);
    let surface = Hsla { a: 1., ..ui.editor }.blend(tint);
    let hue = match tone {
        MessageTone::User => ui.accent,
        MessageTone::SubagentReply => distinct_hue(ui.accent, ui.violet, ui.teal),
        MessageTone::ParentTask => distinct_hue(ui.accent, ui.teal, ui.amber),
    };
    ensure_aa_contrast(Hsla { a: 1., ..hue }, surface, 4.65)
}

fn ensure_aa_contrast(color: Hsla, background: Hsla, min: f32) -> Hsla {
    if contrast_ratio(color, background) >= min {
        return color;
    }
    let darken = contrast_ratio(Hsla { l: 0., ..color }, background)
        > contrast_ratio(Hsla { l: 1., ..color }, background);
    let (mut low, mut high) = if darken {
        (0.0_f32, color.l)
    } else {
        (color.l, 1.0_f32)
    };
    let mut best = Hsla {
        l: if darken { 0.0 } else { 1.0 },
        ..color
    };
    for _ in 0..18 {
        let mid = (low + high) * 0.5;
        let probe = Hsla { l: mid, ..color };
        if contrast_ratio(probe, background) >= min {
            best = probe;
            if darken {
                low = mid;
            } else {
                high = mid;
            }
        } else if darken {
            high = mid;
        } else {
            low = mid;
        }
    }
    best
}

fn contrast_ratio(a: Hsla, b: Hsla) -> f32 {
    let lum = |c: Hsla| {
        let rgba = gpui::Rgba::from(Hsla { a: 1., ..c });
        let lin = |v: f32| {
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(rgba.r) + 0.7152 * lin(rgba.g) + 0.0722 * lin(rgba.b)
    };
    let (l1, l2) = (lum(a), lum(b));
    (l1.max(l2) + 0.05) / (l1.min(l2) + 0.05)
}

/// Chooses `preferred` unless the user's `accent` is already close to it in hue, in which case
/// `fallback` guarantees unmistakable color separation.
fn distinct_hue(accent: Hsla, preferred: Hsla, fallback: Hsla) -> Hsla {
    if accent.s >= 0.15 && hue_distance(accent.h, preferred.h) < 0.13 {
        fallback
    } else {
        preferred
    }
}

fn hue_distance(a: f32, b: f32) -> f32 {
    let diff = (a - b).abs().rem_euclid(1.0);
    diff.min(1.0 - diff)
}

fn is_valid_envelope_header(line: &str, prefixes: &[&str]) -> bool {
    let Some(rest) = prefixes.iter().find_map(|prefix| line.strip_prefix(prefix)) else {
        return false;
    };
    let Some((label, source)) = rest
        .strip_suffix(")]")
        .and_then(|inner| inner.rsplit_once(SESSION_MARKER))
    else {
        return false;
    };
    !label.is_empty()
        && !source.is_empty()
        && !label.contains(['\n', '\r'])
        && !source.contains(['\n', '\r'])
}

fn split_leading_envelope<'a>(text: &'a str, prefixes: &[&str]) -> Option<&'a str> {
    let trimmed = text.trim_start();
    let (header, body) = trimmed
        .split_once("\r\n\r\n")
        .or_else(|| trimmed.split_once("\n\n"))?;
    if !is_valid_envelope_header(header.trim_end(), prefixes) {
        return None;
    }
    let body = body.trim();
    (!body.is_empty()).then_some(body)
}

fn strip_reply_envelope(text: &str) -> Option<Cow<'_, str>> {
    let body = split_leading_envelope(text, &[REPLY_PREFIX])?;
    Some(strip_batched_reply_headers(body))
}

fn strip_parent_envelope(text: &str) -> Option<Cow<'_, str>> {
    let trimmed = text.trim_start();
    let after_ctx = trimmed
        .strip_prefix(SUBAGENT_CONTEXT)
        .and_then(|rest| {
            rest.strip_prefix("\r\n\r\n")
                .or_else(|| rest.strip_prefix("\n\n"))
        })
        .unwrap_or(trimmed);
    let body = split_leading_envelope(after_ctx, &[PARENT_TASK_PREFIX, PARENT_FOLLOWUP_PREFIX])?;
    Some(Cow::Borrowed(body))
}

/// Removes raw `[Reply from subagent "..." (session ...)]` separator lines inside a batched
/// subagent reply without inserting sender names or rewriting user prose.
pub(crate) fn strip_batched_reply_headers(text: &str) -> Cow<'_, str> {
    let trimmed = text.trim();
    if !trimmed.contains(REPLY_PREFIX) {
        return Cow::Borrowed(trimmed);
    }
    let normalized = if trimmed.contains("\r\n") {
        Cow::Owned(trimmed.replace("\r\n", "\n"))
    } else {
        Cow::Borrowed(trimmed)
    };
    let mut kept: Vec<&str> = Vec::new();
    let mut stripped = false;
    for part in normalized.split("\n\n") {
        let candidate = part.trim();
        if is_valid_envelope_header(candidate, &[REPLY_PREFIX]) {
            stripped = true;
            continue;
        }
        if !candidate.is_empty() {
            kept.push(part);
        }
    }
    if stripped && !kept.is_empty() {
        Cow::Owned(kept.join("\n\n"))
    } else {
        Cow::Borrowed(trimmed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_base::theme::{Appearance, Theme};
    use gpui::Rgba;

    fn entry(text: &str, sender: Option<AgentSender>) -> UserEntry {
        UserEntry {
            sender,
            uuid: None,
            text: text.into(),
            images: Vec::new(),
            queued: false,
            cancelled: false,
            at: None,
        }
    }

    fn contrast(a: Hsla, b: Hsla) -> f32 {
        let lum = |c: Hsla| {
            let rgba = Rgba::from(c);
            let lin = |v: f32| {
                if v <= 0.03928 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * lin(rgba.r) + 0.7152 * lin(rgba.g) + 0.0722 * lin(rgba.b)
        };
        let (l1, l2) = (lum(a), lum(b));
        (l1.max(l2) + 0.05) / (l1.min(l2) + 0.05)
    }

    fn rgb_distance(a: Hsla, b: Hsla) -> f32 {
        let (a, b) = (Rgba::from(a), Rgba::from(b));
        ((a.r - b.r).powi(2) + (a.g - b.g).powi(2) + (a.b - b.b).powi(2)).sqrt()
    }

    #[test]
    fn classifies_live_and_legacy_subagent_replies_without_raw_headers() {
        let legacy = entry(
            "[Reply from subagent \"Reviewer\" (session abc-123)]\n\nAll 42 checks passed.",
            None,
        );
        let (tone, body) = classify_user_message(&legacy);
        assert_eq!(tone, MessageTone::SubagentReply);
        assert_eq!(body, "All 42 checks passed.");

        let batched = entry(
            "[Reply from subagent \"One\" (session s1)]\n\nFirst result.\n\n[Reply from subagent \"Two\" (session s2)]\n\nSecond result.",
            None,
        );
        let (tone, body) = classify_user_message(&batched);
        assert_eq!(tone, MessageTone::SubagentReply);
        assert_eq!(body, "First result.\n\nSecond result.");

        let live = entry(
            "Done.\n\n[Reply from subagent \"Extra\" (session s3)]\n\nAlso done.",
            Some(AgentSender::Subagent("Worker".into())),
        );
        let (tone, body) = classify_user_message(&live);
        assert_eq!(tone, MessageTone::SubagentReply);
        assert_eq!(body, "Done.\n\nAlso done.");

        let legacy_parent = entry(
            &format!(
                "{SUBAGENT_CONTEXT}\n\n[Task from parent agent \"Lead\" (session p1)]\n\nRun tests."
            ),
            None,
        );
        let (tone, body) = classify_user_message(&legacy_parent);
        assert_eq!(tone, MessageTone::ParentTask);
        assert_eq!(body, "Run tests.");

        let legacy_followup = entry(
            "[Follow-up from parent agent \"Lead\" (session p1)]\r\n\r\nCheck dark theme too.",
            None,
        );
        let (tone, body) = classify_user_message(&legacy_followup);
        assert_eq!(tone, MessageTone::ParentTask);
        assert_eq!(body, "Check dark theme too.");

        let trailing_nl_batch = entry(
            "First\n\n\n[Reply from subagent \"Two\" (session s2)]\n\nSecond",
            Some(AgentSender::Subagent("One".into())),
        );
        let (tone, body) = classify_user_message(&trailing_nl_batch);
        assert_eq!(tone, MessageTone::SubagentReply);
        assert_eq!(body, "First\n\nSecond");
    }

    #[test]
    fn ordinary_user_messages_and_prose_mentions_stay_user_tone() {
        let plain = entry(
            "Please check [Reply from subagent \"x\" (session y)] handling.",
            None,
        );
        let (tone, body) = classify_user_message(&plain);
        assert_eq!(tone, MessageTone::User);
        assert_eq!(body, plain.text);

        let header_only = entry("[Reply from subagent \"x\" (session y)]", None);
        let (tone, body) = classify_user_message(&header_only);
        assert_eq!(tone, MessageTone::User);
        assert_eq!(body, header_only.text);
    }

    #[test]
    fn user_subagent_and_editor_surfaces_are_distinct_and_readable_across_themes() {
        for appearance in [Appearance::Light, Appearance::Dark] {
            for base in [Theme::native(appearance), Theme::base(appearance)] {
                let mut variants = vec![base.ui];
                // Also verify when user chooses a violet/purple custom accent!
                let mut purple_accent = base.ui;
                purple_accent.accent = base.ui.violet;
                variants.push(purple_accent);

                for ui in variants {
                    let (user_tint, _) = message_surface_colors(MessageTone::User, ui);
                    let (sub_tint, _) = message_surface_colors(MessageTone::SubagentReply, ui);
                    let (parent_tint, _) = message_surface_colors(MessageTone::ParentTask, ui);
                    let user_bg = ui.editor.blend(user_tint);
                    let sub_bg = ui.editor.blend(sub_tint);
                    let parent_bg = ui.editor.blend(parent_tint);

                    assert!(
                        contrast(ui.foreground, user_bg) >= 4.5,
                        "user bubble contrast too low in {appearance:?}"
                    );
                    assert!(
                        contrast(ui.foreground, sub_bg) >= 4.5,
                        "subagent reply contrast too low in {appearance:?}"
                    );
                    assert!(
                        contrast(ui.foreground, parent_bg) >= 4.5,
                        "parent message contrast too low in {appearance:?}"
                    );
                    assert!(
                        contrast(message_label_color(MessageTone::SubagentReply, ui), sub_bg)
                            >= 4.5,
                        "subagent label contrast too low in {appearance:?}"
                    );
                    assert!(
                        contrast(message_label_color(MessageTone::ParentTask, ui), parent_bg)
                            >= 4.5,
                        "parent label contrast too low in {appearance:?}"
                    );
                    assert!(
                        rgb_distance(user_bg, ui.editor) > 0.03,
                        "user bubble blends into editor in {appearance:?}"
                    );
                    assert!(
                        rgb_distance(sub_bg, ui.editor) > 0.03,
                        "subagent reply blends into editor in {appearance:?}"
                    );
                    assert!(
                        rgb_distance(user_bg, sub_bg) > 0.025,
                        "user bubble and subagent reply are too similar in {appearance:?}"
                    );

                    // Selection remains visually distinct over both surfaces.
                    let user_sel = user_bg.blend(ui.selection);
                    let sub_sel = sub_bg.blend(ui.selection);
                    assert!(rgb_distance(user_sel, user_bg) > 0.03);
                    assert!(rgb_distance(sub_sel, sub_bg) > 0.03);
                }
            }
        }
    }
}
