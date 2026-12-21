//! Dispatch window calls and schedule the replies that need files or Git.

use std::path::PathBuf;
use std::sync::mpsc::Sender;

use flux_git::FileStatus;
use flux_plugin::api::diagnostics::{Diagnostic as ApiDiagnostic, FileDiagnostics};
use flux_plugin::runtime::{WindowCall, WindowReply};
use gpui::{AppContext as _, ClipboardItem, Context, Window};

/// `system.open-url`: the default browser — in a scenario with `FLUX_SCENARIO_OPEN_URL=<file>`,
/// a line in that file instead (the author's browser stays alone; a scenario reads the address,
/// say an OAuth sign-in's, and plays the browser).
use crate::base::links::open_url;
use crate::editor::diagnostics::KnownFile;
use crate::i18n::{tr, trf};
use crate::plugins::services::calls::{
    changes, collect_diagnostics, file_diff, from_editor, repositories,
};
use crate::plugins::{path_text, resolve};
use crate::project::task_contexts;
use crate::workspace::Workspace;

/// Carries out a plugin's [`WindowCall`] and replies through `reply`.
pub(crate) fn window_call(
    workspace: &mut Workspace,
    plugin: &str,
    call: &WindowCall,
    reply: &Sender<WindowReply>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let send = |answer: WindowReply| {
        reply.send(answer).ok();
    };
    match call {
        WindowCall::OpenTerminal(options) => send(WindowReply::Opened(
            crate::plugins::terminals::open(workspace, plugin, options, window, cx),
        )),
        WindowCall::SendText { terminal, text } => send(WindowReply::Done(
            crate::plugins::terminals::send_text(workspace, plugin, *terminal, text, cx),
        )),
        WindowCall::ShowTerminal { terminal, focus } => send(WindowReply::Done(
            crate::plugins::terminals::show(workspace, plugin, *terminal, *focus, window, cx),
        )),
        WindowCall::CloseTerminal(terminal) => {
            crate::plugins::terminals::close(workspace, plugin, *terminal, window, cx)
        }
        WindowCall::Propose { id, proposal } => send(WindowReply::Done(
            crate::plugins::review::propose(workspace, plugin, *id, proposal, window, cx),
        )),
        WindowCall::Withdraw(id) => crate::plugins::review::withdraw(workspace, plugin, *id, cx),
        WindowCall::CloseEditor(id) => {
            send(WindowReply::Done(close_editor(workspace, *id, window, cx)))
        }
        WindowCall::Repositories => send(WindowReply::Repositories(repositories(
            workspace.git().read(cx),
        ))),
        WindowCall::GitStatus => send(WindowReply::Changes(changes(workspace.git().read(cx)))),
        WindowCall::GitDiff(path) => git_diff(workspace, path, reply.clone(), cx),
        WindowCall::Diagnostics(path) => {
            get_diagnostics(workspace, path.as_deref(), reply.clone(), cx)
        }
        WindowCall::PublishDiagnostics { path, diagnostics } => {
            let path = resolve(workspace.root(), path);
            let diagnostics = diagnostics.clone();
            workspace.plugins.update(cx, |store, cx| {
                store.publish_diagnostics(plugin, path, diagnostics, cx)
            });
        }
        WindowCall::ClearDiagnostics => workspace
            .plugins
            .update(cx, |store, cx| store.clear_diagnostics(plugin, cx)),
        WindowCall::OpenUrl(url) => open_url(url, cx),
        // API 0.5: a file of the plugin's data folder, or one the user gave it.
        WindowCall::OpenFile { path, reveal } => {
            let path = std::path::Path::new(path);
            if crate::plugins::images::allowed(plugin, path, cx) {
                match reveal {
                    true => crate::plugins::conversation::reveal_path(path, cx),
                    false => crate::plugins::conversation::open_with_system(path, cx),
                }
            } else {
                log::warn!(
                    "plugin {plugin}: {} is neither in its data folder nor given to it, not opened",
                    path.display()
                );
            }
        }
        WindowCall::CopyText(text) => {
            cx.write_to_clipboard(ClipboardItem::new_string(text.clone()))
        }
        // API 0.3 (part 10.3).
        WindowCall::OpenSettings => crate::plugins::settings::open(workspace, plugin, window, cx),
        WindowCall::GitBranches(root) => {
            crate::plugins::git::branches(workspace, root, reply.clone(), cx)
        }
        WindowCall::GitNewBranch {
            id,
            root,
            name,
            start,
            quiet,
        } => crate::plugins::git::new_branch(
            workspace,
            plugin,
            crate::plugins::git::Operation {
                id: *id,
                quiet: *quiet,
            },
            root,
            name,
            start.as_deref(),
            window,
            cx,
        ),
        WindowCall::GitCheckout {
            id,
            root,
            branch,
            quiet,
        } => crate::plugins::git::checkout(
            workspace,
            plugin,
            crate::plugins::git::Operation {
                id: *id,
                quiet: *quiet,
            },
            root,
            branch,
            window,
            cx,
        ),
        WindowCall::SetCommitTemplate(template) => {
            crate::plugins::git::set_commit_template(workspace, plugin, template.clone(), cx)
        }
        WindowCall::SetLinkPatterns(patterns) => send(WindowReply::Done(set_link_patterns(
            workspace, plugin, patterns, cx,
        ))),
        WindowCall::DescribeLink { request, markdown } => {
            crate::base::links::describe(plugin, *request, markdown.clone(), cx)
        }
        WindowCall::NewClaudeSession(spec) => {
            crate::plugins::claude::new_session(workspace, plugin, spec, reply.clone(), window, cx)
        }
        WindowCall::SwitchContext { save, load } => task_contexts::switch_for_plugin(
            workspace,
            plugin,
            save.clone(),
            load.clone(),
            reply.clone(),
            window,
            cx,
        ),
        WindowCall::RemoveContext(key) => {
            task_contexts::remove_for_plugin(workspace, plugin, key, cx)
        }
    }
}

// --- Tabs ---

/// `editors.close`: closes the document's tab, unless it has unsaved changes.
fn close_editor(
    workspace: &mut Workspace,
    id: u64,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Result<(), String> {
    let Some(editor) = workspace
        .editors(cx)
        .into_iter()
        .find(|editor| editor.entity_id().as_u64() == id)
    else {
        return Err(tr("The document is closed").into());
    };
    if editor.read(cx).document().is_modified() {
        return Err(
            tr("The document has unsaved changes: they are the user's to decide about").into(),
        );
    }
    workspace.remove_tab(&editor, window, cx);
    // A working copy a diff opened has no tab of its own: it stays with the diff.
    if workspace.editors(cx).contains(&editor) {
        return Err(tr("The document has no tab of its own: it is shown in a diff").into());
    }
    Ok(())
}

// --- Git ---

/// `git.diff`: the file's diff against HEAD, read in the background; the reply goes from there.
fn git_diff(
    workspace: &Workspace,
    path: &str,
    reply: Sender<WindowReply>,
    cx: &mut Context<Workspace>,
) {
    let path = resolve(workspace.root(), path);
    let git = workspace.git().read(cx);
    let Some(entry) = git.repo_for(&path) else {
        let error = trf(
            "{0} isn't in a Git repository of the project",
            &[&path_text(&path)],
        );
        reply.send(WindowReply::Text(Err(error))).ok();
        return;
    };
    let repo = entry.repo.clone();
    let untracked = git.status_of(&path) == Some(FileStatus::Untracked);
    cx.background_spawn(async move {
        reply
            .send(WindowReply::Text(file_diff(&repo, &path, untracked)))
            .ok();
    })
    .detach();
}

// --- Problems ---

/// `diagnostics.get`: the problems Flux knows of — in one file (`path`), or in every file with
/// problems. Open documents are read now; what servers published for other files has the servers'
/// positions (UTF-16), turned into characters with the file's text read in the background.
fn get_diagnostics(
    workspace: &Workspace,
    path: Option<&str>,
    reply: Sender<WindowReply>,
    cx: &mut Context<Workspace>,
) {
    let wanted =
        path.map(|path| crate::editor::navigation::canonical(&resolve(workspace.root(), path)));
    let mut ready: Vec<FileDiagnostics> = Vec::new();
    let mut published: Vec<(PathBuf, Vec<flux_lsp::lsp_types::Diagnostic>)> = Vec::new();
    let mut open: Vec<PathBuf> = Vec::new();
    for (file, known) in
        crate::editor::diagnostics::known_files(workspace.editors(cx), &workspace.lsp, cx)
    {
        let canonical = crate::editor::navigation::canonical(&file);
        if let KnownFile::Open(_) = known {
            open.push(canonical.clone());
        }
        if wanted.as_ref().is_some_and(|wanted| *wanted != canonical) {
            continue;
        }
        match known {
            KnownFile::Open(editor) => {
                let editor = editor.read(cx);
                let text = editor.document().text();
                let diagnostics: Vec<ApiDiagnostic> = editor
                    .diagnostics()
                    .iter()
                    .map(|diagnostic| from_editor(text, diagnostic))
                    .collect();
                if !diagnostics.is_empty() {
                    ready.push(FileDiagnostics {
                        path: path_text(&file),
                        diagnostics,
                    });
                }
            }
            KnownFile::Published(diagnostics) => published.push((file, diagnostics)),
        }
    }
    let plugins: Vec<(PathBuf, Vec<ApiDiagnostic>)> = workspace
        .plugins
        .read(cx)
        .published_elsewhere(&open)
        .into_iter()
        .filter(|(file, _)| {
            wanted
                .as_ref()
                .is_none_or(|wanted| *wanted == crate::editor::navigation::canonical(file))
        })
        .collect();
    cx.background_spawn(async move {
        let files = collect_diagnostics(ready, published, plugins);
        reply.send(WindowReply::Diagnostics(files)).ok();
    })
    .detach();
}

fn set_link_patterns(
    workspace: &Workspace,
    plugin: &str,
    patterns: &[flux_plugin::api::links::LinkPattern],
    cx: &mut gpui::App,
) -> Result<(), String> {
    crate::base::links::set_patterns(
        &workspace.plugins,
        crate::plugins::PluginStore::send_to,
        plugin,
        patterns,
        cx,
    )
}
