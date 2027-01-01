//! How a status looks, and where the search of Settings finds the block.

use flux_base::membership::MemberRole;
use gpui::Hsla;

use crate::base::icons::IconName;
use crate::base::params::Extra;
use crate::base::theme::UiColors;
use crate::i18n::tr;

/// The block's place on the page: links lead to it.
pub(crate) const PLACE: &str = "membership.status";

/// The sign of a role and its tone.
pub(crate) fn role_sign(role: MemberRole, ui: UiColors) -> (IconName, Hsla) {
    match role {
        MemberRole::Nda => (IconName::Shield, ui.violet),
        MemberRole::Founder => (IconName::StarFilled, ui.amber),
        MemberRole::Pioneer | MemberRole::PioneerFriend => (IconName::Star, ui.accent_text),
        MemberRole::Resident => (IconName::CheckCircle, ui.green),
        MemberRole::Member => (IconName::Logo, ui.text_muted),
    }
}

pub(in crate::frame) fn extra() -> Extra {
    Extra::new(PLACE, tr("Status in Flux"))
        .hint(tr("The status of a beta tester, by the code from an email"))
        .words(tr(
            "beta email code founder pioneer resident member account",
        ))
}
