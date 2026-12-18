use gpui::{App, EntityId};

use crate::agents::api::SessionRef;
use crate::agents::ui::console::{RowId, RowKey, Section};

/// The CLI's id of a session of the console (a new one's before its first turn too).
pub(in crate::agents::ui::console) fn session_id(item: &SessionRef, cx: &App) -> Option<String> {
    match item {
        SessionRef::Live(session) => session.read(cx).cli_id().map(str::to_string),
        SessionRef::Saved(saved) => Some(saved.id.clone()),
    }
}

/// Returns the updated selection when a live session's editor tab becomes active, or `None` if
/// the selection already points to it or the session is hidden by the active filter.
pub(in crate::agents::ui::console) fn next_selected_for_live_session(
    current: Option<&RowKey>,
    visible_rows: &[RowKey],
    session: EntityId,
) -> Option<RowKey> {
    let target = RowKey {
        section: Section::Now,
        id: RowId::Live(session),
    };
    if current == Some(&target) {
        return None;
    }
    visible_rows
        .iter()
        .any(|key| key == &target)
        .then_some(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_chat_tab_moves_console_selection_when_visible() {
        let s1 = EntityId::from(1u64);
        let s2 = EntityId::from(2u64);
        let k1 = RowKey {
            section: Section::Now,
            id: RowId::Live(s1),
        };
        let k2 = RowKey {
            section: Section::Now,
            id: RowId::Live(s2),
        };
        let visible = vec![k1.clone(), k2.clone()];

        assert_eq!(
            next_selected_for_live_session(Some(&k1), &visible, s2),
            Some(k2.clone())
        );
        assert_eq!(
            next_selected_for_live_session(Some(&k2), &visible, s2),
            None
        );
        assert_eq!(
            next_selected_for_live_session(Some(&k1), std::slice::from_ref(&k1), s2),
            None,
            "hidden by agent filter — do not select an invisible row"
        );
    }
}
