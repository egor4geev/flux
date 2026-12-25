//! The keys of problems: going to the next and the previous one.

use gpui::{App, Context, Div, InteractiveElement, KeyBinding, actions};

use crate::Editor;
use flux_base::i18n::tr;

actions!(diagnostics, [NextProblem, PreviousProblem, ToggleProblems]);

pub fn init(cx: &mut App) {
    let context = Some("Editor");
    flux_base::keymap::bind_keys(
        cx,
        [
            // As in JetBrains: Next / Previous Highlighted Error.
            KeyBinding::new("f2", NextProblem, context),
            KeyBinding::new("shift-f2", PreviousProblem, context),
            // The Problems panel, as in JetBrains.
            KeyBinding::new("cmd-6", ToggleProblems, Some("Workspace")),
        ],
    );
}

/// F2 / Shift+F2: the cursor goes to the start of the next / previous problem; its popup shows at
/// the caret (as JetBrains' error tooltip: Fix with Claude, More actions… ⌥↵) and its message goes
/// to the status bar.
fn go_to_problem(editor: &mut Editor, forward: bool, cx: &mut Context<Editor>) {
    let head = editor.document.selection().primary().head;
    let Some(stop) = editor.diagnostics.next_stop(head, forward) else {
        editor.show_status(tr("No problems").into(), cx);
        return;
    };
    let (start, summary) = (stop.range.start, stop.summary());
    editor.select_range(start..start, cx);
    editor.show_status(summary.into(), cx);
    crate::hover::show_problem(editor, start, cx);
}

/// Registers the editor actions of this module.
pub fn actions(root: Div, cx: &mut Context<Editor>) -> Div {
    root.on_action(cx.listener(|editor, _: &NextProblem, _, cx| go_to_problem(editor, true, cx)))
        .on_action(
            cx.listener(|editor, _: &PreviousProblem, _, cx| go_to_problem(editor, false, cx)),
        )
}
