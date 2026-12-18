use std::path::PathBuf;

use flux_plugin::install::{Candidate, CandidateKind};
use gpui::{
    App, AppContext as _, AsyncWindowContext, Context, PathPromptOptions, SharedString, WeakEntity,
    Window,
};

use crate::base::dialog::Dialog;
use crate::frame::settings_view;
use crate::i18n::{tr, trf};
use crate::plugins::ui::manager::{PluginManager, manifest_lines, translated};
use crate::workspace::Workspace;

/// «Install Plugin from Disk…»: picks a folder or an archive, asks about the plugin's
/// permissions, installs it, and shows it in Settings → Plugins.
pub fn install_from_disk(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let _ = workspace;
    run_install(cx.weak_entity(), None, window, cx);
}

/// The install flow: the file panel, reading the plugin, the question, installing. `manager` — the
/// Plugins page the flow started from: it then selects the plugin; without it, Settings open on
/// it.
pub(in crate::plugins::ui::manager) fn run_install(
    workspace: WeakEntity<Workspace>,
    manager: Option<WeakEntity<PluginManager>>,
    window: &mut Window,
    cx: &mut App,
) {
    // A scenario can't drive the system file panel: it names the plugin in the environment.
    #[cfg(feature = "scenario")]
    if let Some(path) = std::env::var_os("FLUX_SCENARIO_INSTALL_PATH") {
        let path = PathBuf::from(path);
        window
            .spawn(cx, async move |cx| {
                install_path(path, workspace, manager, cx).await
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
            install_path(path, workspace, manager, cx).await
        })
        .detach();
}

/// Reads the plugin at `path`, asks the user, installs it.
async fn install_path(
    path: PathBuf,
    workspace: WeakEntity<Workspace>,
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
                .message(reason)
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
    let installed = workspace.update(cx, |workspace, cx| {
        workspace
            .plugins
            .update(cx, |store, cx| store.install(candidate, cx))
    });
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
                workspace
                    .update_in(cx, |workspace, window, cx| {
                        settings_view::open_plugin(workspace, id, window, cx)
                    })
                    .ok();
            }
        }
    }
}

/// The index of Install in [`install_question`].
pub(crate) const INSTALL: usize = 0;

/// Bundled plugins that are part of Flux: they can't be turned off (Flux needs a theme).
pub(crate) const ESSENTIAL: &[&str] = &["flux.themes"];

/// Whether the plugin is part of Flux ([`ESSENTIAL`]).
pub(crate) fn is_essential(id: &str) -> bool {
    ESSENTIAL.contains(&id)
}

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
    use crate::plugins::PluginStatus;
    use crate::plugins::ui::manager::{Shown, permission_lines};
    use flux_plugin::log::PluginLog;
    use flux_plugin::manifest::Manifest;
    use flux_plugin::registry::{PluginEntry, PluginFiles, PluginSource};
    use std::sync::Arc;

    fn candidate(manifest: &str, kind: CandidateKind) -> Candidate {
        let manifest = Manifest::parse(manifest).unwrap();
        Candidate {
            entry: PluginEntry {
                manifest,
                files: PluginFiles::Embedded(&[]),
                source: PluginSource::Installed,
                locales: Default::default(),
                problem: None,
            },
            path: PathBuf::from("/tmp/hello"),
            kind,
        }
    }

    #[test]
    fn the_service_helpers_and_tools_read_in_plain_words() {
        let platform = flux_plugin::manifest::helper_platform().unwrap_or("macos-aarch64");
        let manifest = Manifest::parse(&format!(
            "id = \"someone.chat\"\nname = \"Chat\"\nversion = \"1.0.0\"\napi = \"0.5\"\n\
             service = true\n\n[[helpers]]\nname = \"chat-helper\"\n\
             [helpers.platforms.{platform}]\nurl = \"https://github.com/someone/chat/x.gz\"\n\
             sha256 = \"{}\"\n\n[[tools]]\nname = \"read_chat\"\ntitle = \"Read a chat\"\n\
             description = \"Reads.\"\n\n[[tools]]\nname = \"reply\"\ntitle = \"Reply\"\n\
             description = \"Replies.\"\nwrite = true\n",
            "a".repeat(64)
        ))
        .unwrap();
        let lines: Vec<(String, bool)> = manifest_lines(&manifest, &|text| text.to_string())
            .into_iter()
            .map(|line| (line.text, line.broad))
            .collect();
        let expected = |text: &str, broad| (text.to_string(), broad);
        if flux_plugin::manifest::helper_platform().is_some() {
            assert_eq!(
                lines[0],
                expected(
                    "Download and run its own program chat-helper (github.com)",
                    true
                )
            );
        }
        let rest = &lines[lines.len() - 3..];
        assert_eq!(
            rest,
            [
                expected("Keep working in the background while Flux is open", false),
                expected("Give agents tools: Read a chat", false),
                expected("Give agents tools that ask you before acting: Reply", false),
            ]
        );
    }

    const HELLO: &str = r#"
id = "someone.hello"
name = "Hello"
version = "1.2.0"
api = "0.2"
authors = ["Someone", "Another"]
"#;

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

    fn lines(permissions: &str) -> Vec<(String, bool)> {
        let manifest =
            Manifest::parse(&format!("{HELLO}\n[permissions]\n{permissions}\n")).unwrap();
        permission_lines(&manifest.permissions)
            .into_iter()
            .map(|line| (line.text, line.broad))
            .collect()
    }

    #[test]
    fn permissions_read_in_plain_words() {
        // Worded for the system: Windows says "this computer".
        let server = if cfg!(windows) {
            "Accept connections from programs on this computer"
        } else {
            "Accept connections from programs on this Mac"
        };
        assert_eq!(
            lines(
                "project = \"write\"\nnetwork = [\"api.tracker.yandex.net\", \"*.yandex.ru\"]\n\
                 server = true\nprocesses = [\"git\", \"gh\"]\n\
                 folders = [{ path = \"~/.config/gh\" }, { path = \"/tmp/x\", access = \"write\" }]"
            ),
            [
                (
                    "Read, search and change the files of the project".into(),
                    false
                ),
                (
                    "Connect to api.tracker.yandex.net, *.yandex.ru".into(),
                    false
                ),
                (server.into(), false),
                ("Run programs: git, gh".into(), false),
                ("Read the folder ~/.config/gh".into(), false),
                ("Read and change the folder /tmp/x".into(), false),
            ]
        );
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

    #[test]
    fn search_finds_names_ids_and_authors() {
        let entry = candidate(HELLO, CandidateKind::Archive).entry;
        let shown = Shown {
            id: "someone.hello".into(),
            entry: Arc::new(entry),
            status: PluginStatus::Disabled,
            log: PluginLog::memory(),
        };
        assert!(shown.matches(""));
        assert!(shown.matches("hel"));
        assert!(shown.matches("SOMEONE.H"));
        assert!(shown.matches("another"));
        assert!(!shown.matches("todo"));
        assert!(!shown.on());
    }
}
