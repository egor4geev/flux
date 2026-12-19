//! The keys of the commit details.

use gpui::{App, KeyBinding, actions};

actions!(
    commit_details,
    [
        SelectNext,
        SelectPrevious,
        Expand,
        Collapse,
        ShowDiff,
        JumpToSource,
        ToggleTree,
        ExpandAll,
        CollapseAll
    ]
);

pub fn init(cx: &mut App) {
    let context = Some("CommitDetails");
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("down", SelectNext, context),
            KeyBinding::new("up", SelectPrevious, context),
            KeyBinding::new("right", Expand, context),
            KeyBinding::new("left", Collapse, context),
            KeyBinding::new("enter", ShowDiff, context),
            KeyBinding::new("cmd-d", ShowDiff, context),
            KeyBinding::new("f4", JumpToSource, context),
        ],
    );
}
