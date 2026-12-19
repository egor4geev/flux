use std::cell::RefCell;
use std::rc::Rc;

use flux_flow::Flow;
use gpui::App;

use crate::flows::ui::builder_chat::BuilderLink;
use crate::i18n::trf;

/// «Сценарий обновлён: N блоков · ⌘Z — отменить».
pub(in crate::flows::ui::builder_chat) fn trn_blocks(blocks: usize) -> String {
    let count = crate::i18n::trn(blocks, "{n} block", "{n} blocks");
    trf("Workflow updated: {0} · ⌘Z to undo", &[&count])
}

/// The workflow's JSON as the agent reads it.
pub(in crate::flows::ui::builder_chat) fn flow_json(flow: &Flow) -> Option<String> {
    serde_json::to_string_pretty(flow).ok()
}

/// The workflow as the canvas has it, for the agent in front of the user's message, when it
/// changed since the agent last saw it.
pub(in crate::flows::ui::builder_chat) fn hidden_context(
    link: &Rc<RefCell<BuilderLink>>,
    cx: &App,
) -> Option<String> {
    let mut link = link.borrow_mut();
    let id = link.flow_id.clone()?;
    let model = crate::flows::service::global(cx)?;
    let json = model
        .read(cx)
        .snapshot()
        .flows
        .iter()
        .find(|f| f.id == id)
        .and_then(flow_json)?;
    if link.agent_knows.as_deref() == Some(json.as_str()) {
        return None;
    }
    link.agent_knows = Some(json.clone());
    Some(format!(
        "<flux-current-workflow>\nThe user changed the workflow on the canvas since your last \
         version; this is its current state:\n{json}\n</flux-current-workflow>"
    ))
}

/// The first line of a validation error, short enough for a note.
pub(in crate::flows::ui::builder_chat) fn short_reason(err: &str) -> String {
    let first = err.lines().next().unwrap_or(err).trim();
    crate::agents::shorten(first, 160)
}
