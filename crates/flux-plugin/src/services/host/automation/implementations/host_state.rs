use serde_json::Value;

use crate::api::automation as wit;
use crate::automation::{
    self, AutomationCall, EmittedTrigger, EventScope, MAX_LABEL_CHARS, MAX_PAYLOAD_BYTES,
    MAX_TRIGGER_ATTACHMENT_BYTES, MAX_TRIGGER_ATTACHMENTS, MediaAttachment, TriggerSource,
};
use crate::host::HostState;
use crate::manifest::TriggerSourceSpec;
use crate::runtime::{HostCall, InstanceRole};
use crate::services::host::automation::{clamp_chars, unix_now};
use crate::services::host::window::missing;

impl HostState {
    pub(in crate::services::host::automation) fn require_automations(&self) -> Result<(), String> {
        if !self.entry.manifest.permissions.automations {
            return Err(missing("control automations", "automations = true"));
        }
        Ok(())
    }

    pub(in crate::services::host::automation) fn post_automation(&self, call: AutomationCall) {
        self.call(HostCall::Automation { call, reply: None });
    }

    /// `emit`, `emit-scoped`, and `emit-scoped-with-media`: validates the event and attachments
    /// against the manifest and posts it.
    pub(in crate::services::host::automation) fn emit(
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
