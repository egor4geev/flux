use crate::model::pane_menu::{PaneCommand, PaneState};

/// The items of the menu in their order, each with whether it can be chosen.
pub(crate) fn commands(state: PaneState) -> Vec<(PaneCommand, bool)> {
    use PaneCommand::*;
    if state.display {
        return vec![
            (Copy, state.selection),
            (SelectAll, true),
            (Separator, true),
            (Find, true),
        ];
    }
    let mut items = vec![
        (Copy, state.selection),
        (Paste, state.clipboard && !state.ended),
        (SelectAll, true),
        (Separator, true),
        (Find, true),
        (Clear, true),
    ];
    if state.ended {
        items.push((Restart, true));
    } else if let Some(name) = state.running {
        items.push((Interrupt(name), true));
    }
    if state.hosted {
        return items;
    }
    items.extend([
        (Separator, true),
        (NewTerminal, true),
        (SplitRight, true),
        (SplitDown, true),
        (Separator, true),
        (if state.split { ClosePane } else { CloseTab }, true),
    ]);
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has(state: &PaneState, command: PaneCommand) -> Option<bool> {
        let items = commands(state.clone());
        let found = items.into_iter().find(|(item, _)| *item == command);
        found.map(|(_, enabled)| enabled)
    }

    #[test]
    fn the_menu_follows_the_state() {
        let idle = PaneState::default();
        assert_eq!(has(&idle, PaneCommand::Copy), Some(false));
        assert_eq!(has(&idle, PaneCommand::Paste), Some(false));
        assert_eq!(has(&idle, PaneCommand::CloseTab), Some(true));
        assert_eq!(has(&idle, PaneCommand::ClosePane), None);
        assert_eq!(has(&idle, PaneCommand::Restart), None);

        let busy = PaneState {
            selection: true,
            clipboard: true,
            running: Some("cargo".into()),
            split: true,
            ..idle.clone()
        };
        assert_eq!(has(&busy, PaneCommand::Copy), Some(true));
        assert_eq!(has(&busy, PaneCommand::Paste), Some(true));
        assert_eq!(
            has(&busy, PaneCommand::Interrupt("cargo".into())),
            Some(true)
        );
        assert_eq!(has(&busy, PaneCommand::ClosePane), Some(true));
        assert_eq!(has(&busy, PaneCommand::CloseTab), None);

        // Nothing runs in a shell that has ended, and nothing reads what is pasted.
        let ended = PaneState {
            ended: true,
            ..busy
        };
        assert_eq!(has(&ended, PaneCommand::Restart), Some(true));
        assert_eq!(has(&ended, PaneCommand::Interrupt("cargo".into())), None);
        assert_eq!(has(&ended, PaneCommand::Paste), Some(false));
    }

    #[test]
    fn an_output_shown_elsewhere_has_no_tabs() {
        let hosted = PaneState {
            running: Some("cargo".into()),
            hosted: true,
            ..PaneState::default()
        };
        for tabs in [
            PaneCommand::NewTerminal,
            PaneCommand::SplitRight,
            PaneCommand::SplitDown,
            PaneCommand::ClosePane,
            PaneCommand::CloseTab,
        ] {
            assert_eq!(has(&hosted, tabs), None);
        }
        assert_eq!(
            has(&hosted, PaneCommand::Interrupt("cargo".into())),
            Some(true)
        );

        // A shown text is only read.
        let text = PaneState {
            selection: true,
            clipboard: true,
            display: true,
            ..hosted
        };
        let items: Vec<PaneCommand> = commands(text).into_iter().map(|(item, _)| item).collect();
        assert_eq!(
            items,
            [
                PaneCommand::Copy,
                PaneCommand::SelectAll,
                PaneCommand::Separator,
                PaneCommand::Find
            ]
        );
    }
}
