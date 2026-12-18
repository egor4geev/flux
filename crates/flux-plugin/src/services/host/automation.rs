//! `automation` host implementation (API 0.8, ADR-045):
//!
//! - `emit` validates `trigger-id` against the manifest's `[[triggers]]`, enforces service-only
//!   emits for `service = true` plugins, forces the manifest's `source` policy, caps payload size
//!   (64 KB) and label length (200 chars), clamps timestamps to `now`, namespaces `event-id` with
//!   the plugin id, applies per-plugin rate limiting, and posts asynchronously (never blocks).
//! - `emit-scoped` (API 0.9) is `emit` with a scope; a `bound` or `private` event must name its
//!   target (`origin-target`).
//! - `subscriptions` returns the active trigger subscriptions from the in-memory registry.
//! - `set-targets` (API 0.9) replaces the plugin's targets offered to the pickers (in memory, gone
//!   with the instance).
//! - Remote control (`watch`, `status`, `set-flow-enabled`, `set-kill-switch`, `resolve-approval`,
//!   `process-digest`, `dismiss-digest`) requires the `automations` permission — except resolving
//!   a private approval Flux delivered to this plugin (API 0.9). All mutating calls are strictly
//!   post-only so a plugin's thread never deadlocks with a running flow.

use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::api::automation as wit;
use crate::automation::{
    self, ApprovalAction, AutomationCall, AutomationReply, AutomationTarget, EmittedTrigger,
    EventScope, MAX_LABEL_CHARS, MAX_PAYLOAD_BYTES, MAX_TRIGGER_ATTACHMENT_BYTES,
    MAX_TRIGGER_ATTACHMENTS, MediaAttachment, TriggerSource,
};
use crate::host::{HostState, no_answer};
use crate::manifest::TriggerSourceSpec;
use crate::runtime::{HostCall, InstanceRole, State};

use super::window::missing;

/// How long `automation.status()` waits for Flux's reply.
const STATUS_TIMEOUT: Duration = Duration::from_secs(5);

impl HostState {
    fn require_automations(&self) -> Result<(), String> {
        if !self.entry.manifest.permissions.automations {
            return Err(missing("control automations", "automations = true"));
        }
        Ok(())
    }

    fn post_automation(&self, call: AutomationCall) {
        self.call(HostCall::Automation { call, reply: None });
    }

    /// `emit`, `emit-scoped`, and `emit-scoped-with-media`: validates the event and attachments
    /// against the manifest and posts it.
    fn emit(
        &self,
        event: wit::TriggerEvent,
        scope: EventScope,
        attachments: Vec<wit::MediaAttachment>,
    ) -> Result<(), String> {
        if self.entry.manifest.service && self.role != InstanceRole::Service {
            return Err(
                "automation.emit: plugins with service = true may emit triggers only from their service"
                    .into(),
            );
        }
        let Some(spec) = self.entry.manifest.trigger(&event.trigger_id) else {
            return Err(format!(
                "automation.emit: trigger \"{}\" is not declared in [[triggers]]",
                event.trigger_id
            ));
        };
        let raw_event_id = event.event_id.trim();
        if raw_event_id.is_empty() {
            return Err("automation.emit: event-id is empty".into());
        }
        if event.payload.len() > MAX_PAYLOAD_BYTES {
            return Err(format!(
                "automation.emit: payload exceeds {} bytes",
                MAX_PAYLOAD_BYTES
            ));
        }
        let payload: Value = serde_json::from_str(&event.payload)
            .map_err(|err| format!("automation.emit: payload is not valid JSON: {err}"))?;
        if !payload.is_object() {
            return Err("automation.emit: payload must be a JSON object".into());
        }

        // Enforce manifest-declared source policy: a plugin declaring `other-person` can never
        // spoof `author` to unlock full autonomy.
        let reported_source = match event.source {
            wit::EventSource::Author => TriggerSource::Author,
            wit::EventSource::OtherPerson => TriggerSource::OtherPerson,
            wit::EventSource::System => TriggerSource::System,
        };
        let source = match spec.source {
            TriggerSourceSpec::OtherPerson => TriggerSource::OtherPerson,
            TriggerSourceSpec::Author => TriggerSource::Author,
            TriggerSourceSpec::System => TriggerSource::System,
            TriggerSourceSpec::Mixed => reported_source,
        };

        let now = unix_now();
        let created_at_unix = event.created_at_unix.map_or(now, |ts| ts.min(now));
        let origin_target = event
            .origin_target
            .as_deref()
            .map(|s| clamp_chars(s, MAX_LABEL_CHARS))
            .filter(|s| !s.is_empty());
        if scope != EventScope::Open && origin_target.is_none() {
            return Err(
                "automation.emit-scoped: a bound or private event needs its origin-target".into(),
            );
        }
        let label = event
            .label
            .as_deref()
            .map(|s| clamp_chars(s, MAX_LABEL_CHARS))
            .filter(|s| !s.is_empty())
            .or_else(|| origin_target.clone())
            .unwrap_or_else(|| event.trigger_id.clone());

        let mut clean_attachments =
            Vec::with_capacity(attachments.len().min(MAX_TRIGGER_ATTACHMENTS));
        if attachments.len() > MAX_TRIGGER_ATTACHMENTS {
            return Err(format!(
                "automation.emit-scoped-with-media: at most {MAX_TRIGGER_ATTACHMENTS} attachments allowed"
            ));
        }
        for att in attachments {
            if !matches!(
                att.media_type.as_str(),
                "image/jpeg" | "image/png" | "image/webp" | "image/gif"
            ) {
                return Err(format!(
                    "automation.emit-scoped-with-media: unsupported media-type \"{}\"",
                    att.media_type
                ));
            }
            if att.data.is_empty() || att.data.len() > MAX_TRIGGER_ATTACHMENT_BYTES {
                return Err(format!(
                    "automation.emit-scoped-with-media: attachment must be 1..={MAX_TRIGGER_ATTACHMENT_BYTES} bytes"
                ));
            }
            let caption = att
                .caption
                .as_deref()
                .map(|c| clamp_chars(c, MAX_LABEL_CHARS))
                .filter(|c| !c.is_empty());
            clean_attachments.push(MediaAttachment {
                media_type: att.media_type,
                data: att.data,
                caption,
            });
        }

        let rate_limited = !automation::take_rate_token(&self.id);
        let emitted = EmittedTrigger {
            plugin_id: self.id.to_string(),
            trigger_id: event.trigger_id,
            event_id: format!("{}:{raw_event_id}", self.id),
            source,
            self_echo: event.self_echo,
            origin_target,
            label,
            payload,
            created_at_unix,
            rate_limited,
            scope,
            attachments: clean_attachments,
        };
        self.post_automation(AutomationCall::Emit(Box::new(emitted)));
        Ok(())
    }
}

fn clamp_chars(text: &str, max_chars: usize) -> String {
    let trimmed = text.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_string();
    }
    trimmed.chars().take(max_chars).collect()
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl wit::Host for State {
    fn emit(&mut self, event: wit::TriggerEvent) -> Result<(), String> {
        self.host.emit(event, EventScope::Open, Vec::new())
    }

    fn emit_scoped(
        &mut self,
        event: wit::TriggerEvent,
        scope: wit::EventScope,
    ) -> Result<(), String> {
        let scope = match scope {
            wit::EventScope::Open => EventScope::Open,
            wit::EventScope::Bound => EventScope::Bound,
            wit::EventScope::Private => EventScope::Private,
        };
        self.host.emit(event, scope, Vec::new())
    }

    fn emit_scoped_with_media(
        &mut self,
        event: wit::TriggerEvent,
        scope: wit::EventScope,
        attachments: Vec<wit::MediaAttachment>,
    ) -> Result<(), String> {
        let scope = match scope {
            wit::EventScope::Open => EventScope::Open,
            wit::EventScope::Bound => EventScope::Bound,
            wit::EventScope::Private => EventScope::Private,
        };
        self.host.emit(event, scope, attachments)
    }

    fn set_targets(&mut self, targets: Vec<wit::AutomationTarget>) {
        let host = &mut self.host;
        let targets = targets
            .into_iter()
            .map(|t| AutomationTarget {
                id: t.id,
                title: t.title,
                detail: t.detail,
                open: t.open,
                private: t.private,
            })
            .collect();
        automation::set_targets(&host.id, targets, &mut host.offered_targets);
    }

    fn subscriptions(&mut self) -> Vec<wit::TriggerSubscription> {
        automation::subscriptions_for(&self.host.id)
            .into_iter()
            .map(automation::to_wit_sub)
            .collect()
    }

    fn watch(&mut self, on: bool) -> Result<(), String> {
        let host = &mut self.host;
        host.require_automations()?;
        if on {
            if host.watching_automations.is_none() {
                host.watching_automations = Some(automation::watch(&host.id, &host.events));
            }
        } else {
            host.watching_automations = None;
        }
        host.post_automation(AutomationCall::Watch(on));
        Ok(())
    }

    fn status(&mut self) -> Result<wit::EngineStatus, String> {
        self.host.require_automations()?;
        let (reply, answer) = mpsc::channel();
        self.host.call(HostCall::Automation {
            call: AutomationCall::Status,
            reply: Some(reply),
        });
        let started = Instant::now();
        let answer = answer.recv_timeout(STATUS_TIMEOUT);
        self.host.waited += started.elapsed();
        match answer {
            Ok(AutomationReply::Status(status)) => Ok(automation::to_wit_status(status)),
            Ok(AutomationReply::Failed(err)) => Err(err),
            Err(_) => Err(no_answer()),
        }
    }

    fn set_flow_enabled(&mut self, flow_id: String, enabled: bool) -> Result<(), String> {
        self.host.require_automations()?;
        if flow_id.trim().is_empty() {
            return Err("automation.set-flow-enabled: flow-id is empty".into());
        }
        self.host
            .post_automation(AutomationCall::SetFlowEnabled { flow_id, enabled });
        Ok(())
    }

    fn set_kill_switch(&mut self, active: bool) -> Result<(), String> {
        self.host.require_automations()?;
        self.host
            .post_automation(AutomationCall::SetKillSwitch(active));
        Ok(())
    }

    fn resolve_approval(
        &mut self,
        approval_id: String,
        action: wit::ApprovalAction,
    ) -> Result<(), String> {
        // A private approval Flux delivered to this plugin (API 0.9) is the plugin's own to
        // resolve; any other needs the remote-control permission.
        if !automation::may_resolve_private_approval(&self.host.id, &approval_id) {
            self.host.require_automations()?;
        }
        if approval_id.trim().is_empty() {
            return Err("automation.resolve-approval: approval-id is empty".into());
        }
        let action = match action {
            wit::ApprovalAction::Approve => ApprovalAction::Approve,
            wit::ApprovalAction::Edit(text) => ApprovalAction::Edit(text),
            wit::ApprovalAction::Reject => ApprovalAction::Reject,
        };
        self.host.post_automation(AutomationCall::ResolveApproval {
            approval_id,
            action,
        });
        Ok(())
    }

    fn process_digest(&mut self, digest_id: String) -> Result<(), String> {
        self.host.require_automations()?;
        if digest_id.trim().is_empty() {
            return Err("automation.process-digest: digest-id is empty".into());
        }
        self.host
            .post_automation(AutomationCall::ProcessDigest(digest_id));
        Ok(())
    }

    fn dismiss_digest(&mut self, digest_id: String) -> Result<(), String> {
        self.host.require_automations()?;
        if digest_id.trim().is_empty() {
            return Err("automation.dismiss-digest: digest-id is empty".into());
        }
        self.host
            .post_automation(AutomationCall::DismissDigest(digest_id));
        Ok(())
    }
}
