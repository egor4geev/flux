use std::path::PathBuf;

use flux_plugin::install::{Candidate, CandidateKind};
use gpui::{
    App, AppContext as _, AsyncWindowContext, PathPromptOptions, SharedString, WeakEntity, Window,
};

use crate::base::dialog::Dialog;

use crate::PluginStore;
use crate::i18n::{tr, trf};
use crate::model::manager::{manifest_lines, translated};
use crate::ui::manager::PluginManager;

/// «Install Plugin from Disk…»: picks a folder or an archive, asks about the plugin's
/// permissions, installs it, and shows it in Settings → Plugins.
pub fn install_from_disk(plugins: WeakEntity<PluginStore>, window: &mut Window, cx: &mut App) {
    run_install(plugins, None, window, cx);
}

/// The install flow: the file panel, reading the plugin, the question, installing. `manager` — the
/// Plugins page the flow started from: it then selects the plugin; without it, Settings open on
/// it.
pub(in crate::ui::manager) fn run_install(
    plugins: WeakEntity<PluginStore>,
    manager: Option<WeakEntity<PluginManager>>,
    window: &mut Window,
    cx: &mut App,
) {
    // A scenario can't drive the system file panel: it names the plugin in the environment.
    #[cfg(feature = "scenario")]
    if let Some(path) = crate::services::manager::scenario_install_path() {
        window
            .spawn(cx, async move |cx| {
                install_path(path, plugins, manager, cx).await
            })
            .detach();
        return;
    }
    let paths = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: true,
        multiple: false,
        prompt: Some(tr("Install").into()),
    });
    window
        .spawn(cx, async move |cx| {
            let Ok(Ok(Some(paths))) = paths.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            install_path(path, plugins, manager, cx).await
        })
        .detach();
}

/// Reads the plugin at `path`, asks the user, installs it.
async fn install_path(
    path: PathBuf,
    plugins: WeakEntity<PluginStore>,
    manager: Option<WeakEntity<PluginManager>>,
    cx: &mut AsyncWindowContext,
) {
    let inspected = cx
        .background_spawn(async move { flux_plugin::install::inspect(&path) })
        .await;
    let candidate = match inspected {
        Ok(candidate) => candidate,
        Err(reason) => {
            Dialog::warning(tr("Can't install the plugin"))
                .message(not_a_plugin(reason))
                .primary(tr("OK"))
                .show_async(cx)
                .await;
            return;
        }
    };
    let name = translated(&candidate.entry, &candidate.entry.manifest.name).to_string();
    if let Some(problem) = candidate.entry.problem.clone() {
        Dialog::warning(trf("Can't install “{0}”", &[&name]))
            .message(problem)
            .primary(tr("OK"))
            .show_async(cx)
            .await;
        return;
    }
    if install_question(&candidate).show_async(cx).await != Some(INSTALL) {
        return;
    }
    let id = SharedString::from(candidate.entry.id().to_string());
    let installed = plugins.update(cx, |store, cx| store.install(candidate, cx));
    match installed {
        // The window is gone.
        Err(_) => {}
        Ok(Err(reason)) => {
            Dialog::warning(trf("Couldn't install “{0}”", &[&name]))
                .message(reason)
                .primary(tr("OK"))
                .show_async(cx)
                .await;
        }
        Ok(Ok(())) => {
            let shown = manager.is_some_and(|manager| {
                manager
                    .update(cx, |manager, cx| manager.reveal(id.clone(), cx))
                    .is_ok()
            });
            if !shown {
                cx.update(|window, cx| (cx.global::<crate::PluginHost>().reveal)(id, window, cx))
                    .ok();
            }
        }
    }
}

/// What `flux-plugin` says of a folder or an archive that is no plugin, in the user's language; its other errors
/// name a file or a line and stay as they are.
fn not_a_plugin(reason: String) -> SharedString {
    match reason.as_str() {
        "The folder has no flux-plugin.toml" => tr("The folder has no flux-plugin.toml").into(),
        "The archive has no flux-plugin.toml" => tr("The archive has no flux-plugin.toml").into(),
        "Not a plugin: pick a folder with flux-plugin.toml, or a .zip or .tar.gz archive" => {
            tr("Not a plugin: pick a folder with flux-plugin.toml, or a .zip or .tar.gz archive")
                .into()
        }
        _ => reason.into(),
    }
}

/// The index of Install in [`install_question`].
pub(crate) const INSTALL: usize = 0;

/// The question before installing: who made the plugin and what it will be able to do. A plugin
/// with a broad permission (any server, any program, terminals, Claude Code sessions, a whole home
/// folder) is asked about as a warning, and those lines are in the warning tone.
pub(crate) fn install_question(candidate: &Candidate) -> Dialog {
    let entry = &candidate.entry;
    let manifest = &entry.manifest;
    let mut paragraphs: Vec<String> = Vec::new();
    if !manifest.authors.is_empty() {
        paragraphs.push(trf("By {0}", &[&manifest.authors.join(", ")]));
    }
    if candidate.kind == CandidateKind::Folder {
        paragraphs.push(
            tr("It will be linked as a plugin under development: Flux builds it with cargo and reloads it when it changes.")
                .to_string(),
        );
    }
    let permissions = manifest_lines(manifest, &|text| translated(entry, text).to_string());
    if permissions.is_empty() {
        paragraphs.push(tr("The plugin asks for no special permissions.").to_string());
    } else {
        paragraphs.push(tr("The plugin will be able to:").to_string());
    }
    let name = translated(entry, &manifest.name);
    let title = trf("Install “{0}” {1}?", &[&name, &manifest.version]);
    let mut dialog = if permissions.iter().any(|line| line.broad) {
        Dialog::warning(title)
    } else {
        Dialog::info(title)
    };
    dialog = dialog.message(paragraphs.join("\n\n"));
    for line in permissions {
        dialog = dialog.point(line.icon, line.text, line.broad);
    }
    dialog.primary(tr("Install")).cancel(tr("Cancel"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::manager::{HELLO, candidate, lines};

    #[test]
    fn the_question_lists_who_and_what() {
        let plain = install_question(&candidate(HELLO, CandidateKind::Archive));
        assert_eq!(plain.title.as_ref(), "Install “Hello” 1.2.0?");
        let message = plain.message.unwrap();
        assert!(message.contains("By Someone, Another"));
        assert!(message.contains("no special permissions"));
        assert!(!message.contains("under development"));

        let reads = format!("{HELLO}\n[permissions]\nproject = \"read\"\n");
        let dev = install_question(&candidate(&reads, CandidateKind::Folder));
        let message = dev.message.clone().unwrap();
        assert!(message.ends_with("will be able to:"));
        assert!(message.contains("under development"));
        assert_eq!(dev.points.len(), 1);
        assert_eq!(
            dev.points[0].text.as_ref(),
            "Read and search the files of the project"
        );
        assert!(!dev.points[0].warning);
        assert_eq!(dev.level, gpui::PromptLevel::Info);
        assert_eq!(dev.buttons[INSTALL].label.as_ref(), "Install");
    }

    #[test]
    fn broad_permissions_are_marked() {
        assert_eq!(
            lines(
                "network = [\"api.github.com\", \"*\"]\nprocesses = [\"*\"]\nterminal = true\n\
                 claude = true"
            ),
            [
                ("Connect to any server on the internet".into(), true),
                ("Run any program with your rights".into(), true),
                ("Open terminals and type commands into them".into(), true),
                ("Open agent sessions with its own requests".into(), true),
            ]
        );
        // A shell runs anything; so does a whole home folder.
        assert_eq!(
            lines(
                "processes = [\"git\", \"bash\"]\nfolders = [{ path = \"~\", access = \"write\" }]"
            ),
            [
                ("Run programs: git, bash".into(), true),
                ("Read and change the folder ~".into(), true),
            ]
        );
        let broad = format!("{HELLO}\n[permissions]\nterminal = true\n");
        let question = install_question(&candidate(&broad, CandidateKind::Archive));
        assert_eq!(question.level, gpui::PromptLevel::Warning);
        assert!(question.points[0].warning);
    }
}
