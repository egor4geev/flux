//! The option a permission answer picks among the agent's options.

use flux_agent::{PermissionOption, PermissionOptionKind};

use crate::model::protocol::mode_role_from_id;

pub(in crate::model::translate) fn pick_allow_option(
    options: &[PermissionOption],
    prefer_always: bool,
) -> Option<&PermissionOption> {
    if prefer_always {
        options
            .iter()
            .find(|opt| opt.kind == PermissionOptionKind::AllowAlways)
            .or_else(|| {
                options
                    .iter()
                    .find(|opt| opt.kind == PermissionOptionKind::AllowOnce)
            })
    } else {
        options
            .iter()
            .find(|opt| opt.kind == PermissionOptionKind::AllowOnce)
            .or_else(|| {
                options
                    .iter()
                    .find(|opt| opt.kind == PermissionOptionKind::AllowAlways)
            })
    }
}

pub(in crate::model::translate) fn pick_reject_option(
    options: &[PermissionOption],
) -> Option<&PermissionOption> {
    options
        .iter()
        .find(|opt| opt.kind == PermissionOptionKind::RejectOnce)
        .or_else(|| {
            options
                .iter()
                .find(|opt| opt.kind == PermissionOptionKind::RejectAlways)
        })
}

/// Checks whether a mode ID corresponds to a known semantic role.
#[allow(dead_code)]
fn _mode_role_used(id: &str) -> flux_agent::ModeRole {
    mode_role_from_id(id)
}
