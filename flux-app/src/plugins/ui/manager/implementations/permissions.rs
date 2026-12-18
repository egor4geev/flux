use flux_plugin::manifest::{FolderAccess, Manifest, Permissions, ProjectAccess};
use flux_plugin::registry::PluginEntry;

use crate::base::icons::IconName;
use crate::i18n::{lang_code, tr, trf};
use crate::plugins::ui::manager::PermissionLine;

/// Programs that run any other program: a plugin allowed one of them may run anything.
const SHELLS: &[&str] = &[
    "sh",
    "bash",
    "zsh",
    "fish",
    "dash",
    "ksh",
    "csh",
    "tcsh",
    "env",
    "xargs",
    "sudo",
    "su",
    "osascript",
    "python",
    "python3",
    "node",
    "ruby",
    "perl",
    "deno",
    "bun",
];

/// What the permissions let a plugin do, in plain words: the project's files, the network, the
/// local server, programs, terminals, Claude Code sessions, every Claude session for remote work
/// and the tasks of other plugins (API 0.6), folders outside the project — a line each.
pub(in super::super) fn permission_lines(permissions: &Permissions) -> Vec<PermissionLine> {
    let line = |icon, text: String, broad| PermissionLine { icon, text, broad };
    let mut lines = Vec::new();
    match permissions.project {
        ProjectAccess::None => {}
        ProjectAccess::Read => lines.push(line(
            IconName::FolderOpen,
            tr("Read and search the files of the project").to_string(),
            false,
        )),
        ProjectAccess::Write => lines.push(line(
            IconName::Pencil,
            tr("Read, search and change the files of the project").to_string(),
            false,
        )),
    }
    if permissions.any_host() {
        lines.push(line(
            IconName::Globe,
            tr("Connect to any server on the internet").to_string(),
            true,
        ));
    } else if !permissions.network.is_empty() {
        lines.push(line(
            IconName::Globe,
            trf("Connect to {0}", &[&permissions.network.join(", ")]),
            false,
        ));
    }
    if permissions.server {
        lines.push(line(
            IconName::Plug,
            tr("Accept connections from programs on this Mac").to_string(),
            false,
        ));
    }
    if permissions.any_program() {
        lines.push(line(
            IconName::Command,
            tr("Run any program with your rights").to_string(),
            true,
        ));
    } else if !permissions.processes.is_empty() {
        let shell = permissions
            .processes
            .iter()
            .any(|program| SHELLS.contains(&program.as_str()));
        lines.push(line(
            IconName::Command,
            trf("Run programs: {0}", &[&permissions.processes.join(", ")]),
            shell,
        ));
    }
    if permissions.terminal {
        lines.push(line(
            IconName::Terminal,
            tr("Open terminals and type commands into them").to_string(),
            true,
        ));
    }
    if permissions.claude {
        lines.push(line(
            IconName::Agents,
            tr("Open agent sessions with its own requests").to_string(),
            true,
        ));
    }
    if permissions.claude_remote {
        lines.push(line(
            IconName::Agents,
            tr("Read and write in every agent session and answer requests for you").to_string(),
            true,
        ));
    }
    if permissions.tasks {
        lines.push(line(
            IconName::Checklist,
            tr("Read your tasks from other plugins and run their actions").to_string(),
            false,
        ));
    }
    if permissions.automations {
        lines.push(line(
            IconName::Flows,
            tr("Inspect and control automations, approve drafts, and stop all flows").to_string(),
            true,
        ));
    }
    for folder in &permissions.folders {
        let path = folder.path.trim_end_matches('/');
        let whole = matches!(path, "~" | "") || folder.path == "/";
        let shown = if path.is_empty() { "/" } else { path };
        let text = match folder.access {
            FolderAccess::Read => trf("Read the folder {0}", &[&shown]),
            FolderAccess::Write => trf("Read and change the folder {0}", &[&shown]),
        };
        lines.push(line(IconName::Folder, text, whole));
    }
    lines
}

/// What a plugin may do, in plain words: its permissions, and what API 0.5 and 0.6 add beyond
/// them — its own programs, which Flux downloads and runs (a native program has the user's rights:
/// drawn in the warning tone), its service, the tasks it gives, its actions in the pult, its tools
/// for Claude. `translate` gives the plugin's strings
/// (the tools' titles) in the interface language.
pub(in crate::plugins::ui::manager) fn manifest_lines(
    manifest: &Manifest,
    translate: &dyn Fn(&str) -> String,
) -> Vec<PermissionLine> {
    let mut lines = permission_lines(&manifest.permissions);
    let platform = flux_plugin::manifest::helper_platform();
    for helper in &manifest.helpers {
        let host = platform
            .and_then(|platform| helper.platforms.get(platform))
            .map(|file| url_host(&file.url).to_string())
            .unwrap_or_default();
        let text = if host.is_empty() {
            trf("Download and run its own program {0}", &[&helper.name])
        } else {
            trf(
                "Download and run its own program {0} ({1})",
                &[&helper.name, &host],
            )
        };
        lines.push(PermissionLine {
            icon: IconName::Download,
            text,
            broad: true,
        });
    }
    if manifest.service {
        lines.push(PermissionLine {
            icon: IconName::Clock,
            text: tr("Keep working in the background while Flux is open").to_string(),
            broad: false,
        });
    }
    if manifest.task_source {
        lines.push(PermissionLine {
            icon: IconName::Checklist,
            text: tr("Give your tasks to other plugins that ask, and run its actions on them")
                .to_string(),
            broad: false,
        });
    }
    if !manifest.claude_actions.is_empty() {
        let titles = manifest
            .claude_actions
            .iter()
            .map(|action| translate(&action.title))
            .collect::<Vec<_>>()
            .join(", ");
        lines.push(PermissionLine {
            icon: IconName::Agents,
            text: trf("Add to the sessions in the Agents console: {0}", &[&titles]),
            broad: false,
        });
    }
    let titles = |write: bool| {
        manifest
            .tools
            .iter()
            .filter(|tool| tool.write == write)
            .map(|tool| translate(&tool.title))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let (reading, changing) = (titles(false), titles(true));
    if !reading.is_empty() {
        lines.push(PermissionLine {
            icon: IconName::Agents,
            text: trf("Give agents tools: {0}", &[&reading]),
            broad: false,
        });
    }
    if !changing.is_empty() {
        lines.push(PermissionLine {
            icon: IconName::Agents,
            text: trf(
                "Give agents tools that ask you before acting: {0}",
                &[&changing],
            ),
            broad: false,
        });
    }
    lines
}

/// "https://github.com/a/b" → "github.com".
fn url_host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split(['/', '?', '#']).next().unwrap_or_default()
}

/// A string of the plugin's manifest in the interface language.
pub(in crate::plugins::ui::manager) fn translated<'a>(
    entry: &'a PluginEntry,
    text: &'a str,
) -> &'a str {
    entry.translate(lang_code(), text)
}
