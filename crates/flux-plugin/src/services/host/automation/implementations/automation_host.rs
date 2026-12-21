//! The `automation` interface (API 0.8–0.9): emitting triggers, watching and controlling flows.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::api::automation as wit;
use crate::automation::{
    self, ApprovalAction, AutomationCall, AutomationReply, AutomationTarget, EventScope,
};
use crate::host::no_answer;
use crate::runtime::{HostCall, State};

/// How long `automation.status()` waits for Flux's reply.
const STATUS_TIMEOUT: Duration = Duration::from_secs(5);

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
