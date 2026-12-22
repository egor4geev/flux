//! A mode's role applied to the translator: what it answers by itself and what it asks.

use flux_agent::types::ModeRole;

use crate::protocol::mode_role_from_id;
use crate::translate::CodexTranslator;

pub(in crate::model::factory) fn apply_mode_to_translator(
    translator: &mut CodexTranslator,
    mode_id: &str,
    strip_user_extra_args: bool,
) {
    let role = mode_role_from_id(mode_id);
    let bypass = !strip_user_extra_args && role == ModeRole::BypassPermissions;
    let accept_edits = !strip_user_extra_args && role == ModeRole::AcceptEdits;
    translator.set_bypass_permissions(bypass);
    translator.set_auto_approve_edits(accept_edits);
}
