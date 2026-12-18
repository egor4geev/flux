use crate::event::{ApprovalResolution, DryRunOptions, DryRunReport, TriggerEvent};
use crate::model::FlowId;

pub(in crate::model::engine) enum ServiceCommand {
    Ingest(TriggerEvent),
    DigestRateLimited(TriggerEvent),
    ResolveApproval {
        approval_id: String,
        resolution: ApprovalResolution,
    },
    ProcessDigest(String),
    RunQueuedNow {
        flow_id: FlowId,
        coalesce_key: String,
    },
    SetKillSwitch(bool),
    DryRun {
        flow_id: FlowId,
        event: TriggerEvent,
        options: DryRunOptions,
        reply: std::sync::mpsc::Sender<Result<DryRunReport, String>>,
    },
    Tick,
}
