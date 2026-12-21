use gpui::{Action, App, KeyBinding};

use crate::base::components as ui;
use crate::editor::code_actions;
use crate::project::file_tree;
use crate::search::file_finder;
use crate::welcome::actions::TryTask;
use crate::welcome::ui::guide::{CONTEXT, Tour};
use crate::{agents, git};

/// What a slide teaches: the action of its task (its keys play the picture).
pub(in crate::welcome::ui::tour) fn task_action(tour: Tour) -> Box<dyn Action> {
    match tour {
        Tour::Search => Box::new(file_finder::Toggle),
        Tour::Code => Box::new(code_actions::ShowContextActions),
        Tour::Git => Box::new(git::Commit),
        Tour::Claude => Box::new(agents::ToggleClaude),
        Tour::Windows => Box::new(file_tree::ToggleOpen),
    }
}

/// Binds each task's keys (the keys of the action the slide teaches) to [`TryTask`] in the
/// guide's key context: every binding that works in a window, not only the labelled one — ⇧⌘1
/// arrives as ⌘! ([`ui::window_bindings`]). Runs after the other parts bound their keys
/// (`welcome::init` comes last).
pub fn bind_keys(cx: &mut App) {
    let bindings: Vec<KeyBinding> = Tour::ALL
        .into_iter()
        .flat_map(|tour| {
            let action = task_action(tour);
            let mut bindings = ui::window_bindings(action.as_ref(), cx);
            if bindings.is_empty() {
                bindings.extend(ui::action_binding(action.as_ref(), cx));
            }
            bindings.into_iter().map(move |binding| {
                let keys = binding
                    .keystrokes()
                    .iter()
                    .map(|keystroke| keystroke.unparse())
                    .collect::<Vec<_>>()
                    .join(" ");
                KeyBinding::new(&keys, TryTask(tour), Some(CONTEXT))
            })
        })
        .collect();
    cx.bind_keys(bindings);
}
