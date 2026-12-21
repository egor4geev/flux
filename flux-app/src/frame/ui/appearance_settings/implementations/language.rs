use gpui::App;

use crate::base::settings::{self, LanguageChoice};
use crate::i18n;
use crate::plugins::PluginStatus;
use crate::workspace::Workspace;

/// Chooses the interface language (the Language page, Quick Switch): saved, applied at once — the
/// windows redraw in it and the menu bar is built anew. A running plugin with code got the language
/// when it started and translates its own strings with it: it starts again in the new one (its
/// tool windows stay), as JetBrains IDEs restart for a new language.
pub fn set_language(choice: LanguageChoice, cx: &mut App) {
    settings::update_appearance(cx, |appearance| appearance.language = choice);
    apply_language(cx);
}

/// Puts the language of the settings in use: the windows redraw in it, the menu bar is built
/// anew, the running plugins with code start again if it changed (also after `settings.json`
/// changed on disk, part 10.5).
pub fn apply_language(cx: &mut App) {
    let before = i18n::lang();
    i18n::apply_choice(settings::appearance(cx).language);
    crate::app::menu::rebuild(cx);
    cx.refresh_windows();
    if i18n::lang() != before {
        // After the event that chose it: the windows are free to update then.
        cx.defer(restart_plugins_with_code);
    }
}

/// Starts the running plugins with code of every window again.
fn restart_plugins_with_code(cx: &mut App) {
    for window in cx.windows() {
        let Some(workspace) = window.downcast::<Workspace>() else {
            continue;
        };
        let _ = workspace.update(cx, |workspace, _, cx| {
            workspace.plugins.update(cx, |store, cx| {
                let running: Vec<String> = store
                    .plugins()
                    .iter()
                    .filter(|plugin| {
                        matches!(plugin.status, PluginStatus::Running)
                            && plugin.entry.manifest.wasm.is_some()
                    })
                    .map(|plugin| plugin.id().to_string())
                    .collect();
                for id in running {
                    store.restart(&id, cx);
                }
            })
        });
    }
}
