#[cfg(feature = "scenario")]
use std::fs;
use std::path::{Path, PathBuf};

use flux_core::Document;
use gpui::{Action, Context, Div, prelude::*};

use super::{LastTab, NewFile, ShowMainMenu, ToggleAppearance, Workspace};
use crate::base::keymap::KeyOs;
use crate::base::tab_strip::{NextTab, PrevTab};
use crate::media::image_view::{self, ImageSource};
use crate::{
    base::find_bar,
    editor,
    editor::go_to_line,
    frame::notifications_panel,
    frame::title_bar,
    git::window as git_window,
    plugins,
    project::file_tree,
    search::command_palette,
    search::file_finder,
    search::project_search,
    terminal::actions::{HidePanel, NewTerminal, TogglePanel},
};

/// Go to the tab with the given number (zero-based): ctrl-1…ctrl-8.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = workspace, no_json)]
pub struct ActivateTab(pub usize);

/// Make the directory the window's project root (a recent project on the start screen).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = workspace, no_json)]
pub struct OpenProject(pub PathBuf);

impl Workspace {
    /// The actions of the window, registered on its root as it draws. The order is the order the
    /// listeners were registered in when `render` held them: listeners of the same action run in it.
    pub(super) fn register_actions(
        &self,
        root: Div,
        claude_chat: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let root = Self::window_actions(root, claude_chat, cx);
        let root = Self::editing_actions(root, cx);
        let root = Self::tool_window_actions(root, cx);
        let root = super::problems::problem_actions(root, cx);
        let root = super::areas::area_actions(root, self, cx);
        self.preview_actions(root, cx)
    }

    /// Opening, the menus, the actions of the other parts of Flux (language servers, Git, plugins,
    /// Claude), Automations, projects and new files. `claude_chat` — a chat is current: its
    /// session actions are offered.
    fn window_actions(root: Div, claude_chat: bool, cx: &mut Context<Self>) -> Div {
        root.on_action(cx.listener(Self::open))
            // Windows' title bar has the menu; on macOS the menu bar is the system's.
            .when(title_bar::os() == KeyOs::Windows, |root| {
                root.on_action(
                    cx.listener(|this, _: &ShowMainMenu, window, cx| {
                        this.open_main_menu(window, cx)
                    }),
                )
            })
            // Language server navigation and refactoring.
            .map(|root| super::lsp_navigation::actions(root, cx))
            .on_action(cx.listener(
                |this, _: &crate::frame::settings_view::Toggle, window, cx| {
                    crate::frame::settings_view::toggle(this, window, cx)
                },
            ))
            .map(|root| super::lsp::lsp_actions(root, cx))
            .map(|root| super::lsp_edits::code_action_handlers(root, cx))
            .map(|root| super::git_actions::git_store_actions(root, cx))
            .map(|root| crate::project::popup::workspace_actions(root, cx))
            .map(|root| super::git_dialogs::branch_actions(root, cx))
            .map(|root| super::git_dialogs::sync_actions(root, cx))
            .map(|root| super::git_actions::compare_and_stash_actions(root, cx))
            .map(|root| super::git_actions::conflict_actions(root, cx))
            .map(|root| super::git_dialogs::commit_and_rebase_actions(root, cx))
            .map(|root| super::editor_actions::blame_actions(root, cx))
            .map(|root| super::plugin_requests::workspace_actions(root, cx))
            .map(|root| crate::search::quick_switch::workspace_actions(root, cx))
            .map(|root| crate::frame::editor_menu::workspace_actions(root, cx))
            .map(|root| crate::project::task_contexts::workspace_actions(root, cx))
            .map(|root| Self::claude_actions(root, claude_chat, cx))
            .map(|root| super::home::home_actions(root, cx))
            .map(|root| super::new_project::new_project_actions(root, cx))
            .map(|root| super::frame::frame_actions(root, cx))
            .on_action(
                cx.listener(|this, _: &crate::flows::view::Toggle, window, cx| {
                    this.toggle_flows(window, cx)
                }),
            )
            .on_action(
                cx.listener(|this, _: &crate::flows::view::Open, window, cx| {
                    this.open_flows(window, cx)
                }),
            )
            .on_action(cx.listener(|this, action: &OpenProject, window, cx| {
                this.open_project(action.0.clone(), Vec::new(), window, cx)
            }))
            .on_action(
                cx.listener(|this, action: &editor::actions::OpenFile, window, cx| {
                    this.open_file(action.0.clone(), true, window, cx)
                }),
            )
            .on_action(|_: &ToggleAppearance, _, cx| crate::base::theme::toggle_appearance(cx))
            .on_action(cx.listener(|this, _: &NewFile, window, cx| {
                this.add_document(Document::from_text(""), window, cx)
            }))
            .on_action(cx.listener(
                |this, action: &crate::base::actions::OpenSettingsSection, window, cx| {
                    use crate::base::api::SettingsSection;
                    use crate::frame::settings_view::{Section, open_at};
                    let section = match &action.0 {
                        SettingsSection::Editor => Section::Editor,
                        SettingsSection::Terminal => {
                            let first = "terminal.confirm_terminate".into();
                            return open_at(this, Section::Editor, first, window, cx);
                        }
                        SettingsSection::LanguageServers => Section::LanguageServers,
                        SettingsSection::Agents => Section::Agents,
                        SettingsSection::Plugins => Section::Plugins,
                        SettingsSection::Plugin(id) => Section::Plugin(id.clone()),
                    };
                    crate::frame::settings_view::open(this, section, window, cx);
                },
            ))
    }

    /// Esc, saving, closing, the tabs, the palette and the searches, the find bar.
    fn editing_actions(root: Div, cx: &mut Context<Self>) -> Div {
        root
            // Esc in the editor: an open find bar is closed before the editor clears its selection;
            // when there is nothing to clear (the editor passes Esc on), project search is closed.
            .capture_action(cx.listener(|this, _: &editor::Cancel, window, cx| {
                if this.find_bar.read(cx).is_open() {
                    this.find_bar.update(cx, |bar, cx| bar.close(window, cx));
                    cx.stop_propagation();
                }
            }))
            .on_action(cx.listener(|this, _: &editor::Cancel, _, cx| {
                if this.project_search.read(cx).is_open() {
                    this.project_search
                        .update(cx, |search, cx| search.close(cx));
                }
            }))
            .on_action(cx.listener(|this, _: &editor::Save, _, cx| {
                if let Some(editor) = this.active_editor() {
                    editor.update(cx, |editor, cx| editor.save(cx).detach());
                }
            }))
            .on_action(cx.listener(Self::close_tab_or_leave))
            .on_action(cx.listener(Self::close_window))
            .on_action(cx.listener(|this, _: &NextTab, window, cx| this.cycle(1, window, cx)))
            .on_action(cx.listener(|this, _: &PrevTab, window, cx| this.cycle(-1, window, cx)))
            .on_action(cx.listener(|this, action: &ActivateTab, window, cx| {
                this.activate_place(Some(action.0), window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &LastTab, window, cx| this.activate_place(None, window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &command_palette::Toggle, window, cx| {
                    command_palette::toggle(this, window, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &file_finder::Toggle, window, cx| {
                file_finder::toggle(this, window, cx)
            }))
            .on_action(cx.listener(|this, _: &go_to_line::Toggle, window, cx| {
                super::editor_actions::toggle_go_to_line(this, window, cx)
            }))
            .on_action(cx.listener(|this, _: &find_bar::Deploy, window, cx| {
                this.deploy_find(false, window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &find_bar::DeployReplace, window, cx| {
                    this.deploy_find(true, window, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &find_bar::FindNext, window, cx| {
                this.find_bar
                    .update(cx, |bar, cx| bar.select_next(false, window, cx))
            }))
            .on_action(cx.listener(|this, _: &find_bar::FindPrevious, window, cx| {
                this.find_bar
                    .update(cx, |bar, cx| bar.select_next(true, window, cx))
            }))
    }

    /// The tool windows: the tree, Git, the terminals, notifications, plugins, the commit window,
    /// project search.
    fn tool_window_actions(root: Div, cx: &mut Context<Self>) -> Div {
        root.on_action(
            cx.listener(|this, _: &file_tree::ToggleOpen, window, cx| this.toggle_tree(window, cx)),
        )
        .on_action(
            cx.listener(|this, _: &crate::git::ToggleGitWindow, window, cx| {
                this.toggle_git_window(window, cx)
            }),
        )
        .on_action(
            cx.listener(|this, action: &crate::git::ShowCommitInLog, window, cx| {
                this.show_commit_in_log(action.repo, &action.oid, window, cx)
            }),
        )
        .on_action(
            cx.listener(|this, action: &crate::git::ShowHistory, window, cx| {
                this.show_history(&action.path, action.lines, window, cx)
            }),
        )
        .on_action(cx.listener(|this, _: &git_window::HideWindow, window, cx| {
            this.hide_git_window(window, cx)
        }))
        .on_action(
            cx.listener(|this, _: &TogglePanel, window, cx| this.toggle_terminal(window, cx)),
        )
        .on_action(cx.listener(
            |this, _: &crate::frame::launchpad::ToggleTerminal, window, cx| {
                this.toggle_launchpad_terminal(window, cx)
            },
        ))
        .on_action(cx.listener(|this, _: &NewTerminal, window, cx| this.new_terminal(window, cx)))
        // ⇧Esc hides the panel only from one of its terminals.
        .on_action(cx.listener(|this, _: &HidePanel, window, cx| {
            if this.terminal_panel.read(cx).contains_focus(window, cx) {
                this.hide_terminal(window, cx)
            }
        }))
        .on_action(
            cx.listener(|this, _: &notifications_panel::Toggle, window, cx| {
                this.toggle_notifications(window, cx)
            }),
        )
        .on_action(
            cx.listener(|this, action: &plugins::ToggleToolWindow, window, cx| {
                let key = this
                    .plugins
                    .read(cx)
                    .tool_windows()
                    .iter()
                    .find(|tool| tool.plugin == action.plugin && tool.id == action.window)
                    .map(|tool| tool.key);
                if let Some(key) = key {
                    this.toggle_plugin_tool(key, true, window, cx)
                }
            }),
        )
        .on_action(cx.listener(|this, _: &file_tree::ToggleFocus, window, cx| {
            this.toggle_tree_focus(window, cx)
        }))
        .on_action(cx.listener(
            |this, _: &crate::frame::launchpad::ToggleCommit, window, cx| {
                this.toggle_launchpad_commit(window, cx)
            },
        ))
        .on_action(cx.listener(|this, _: &project_search::Toggle, window, cx| {
            // Project search and other overlay windows are never open at the same time; behind
            // a dialog, it doesn't open.
            if this.dialog_open() {
                return;
            }
            this.dismiss_modal(window, cx);
            // The word under the caret starts a first search; after that only a selection takes the
            // place of the query the window keeps.
            let kept = this.project_search.read(cx).has_query(cx);
            let seed = this.active_editor().and_then(|editor| {
                let editor = editor.read(cx);
                let selected = !editor.document().selection().primary().is_empty();
                (selected || !kept).then(|| editor.search_seed()).flatten()
            });
            this.project_search
                .update(cx, |search, cx| search.toggle(seed, window, cx))
        }))
    }

    /// The picture of an SVG whose text is in front; scenario previews.
    fn preview_actions(&self, root: Div, cx: &mut Context<Self>) -> Div {
        // An SVG's text in front: its picture is a command away (Text | Preview's Preview).
        let svg_text = self
            .active_editor()
            .and_then(|editor| editor.read(cx).document().path().map(Path::to_path_buf))
            .filter(|path| image_view::is_svg(path));
        let root = root.when_some(svg_text, |root, path| {
            root.on_action(
                cx.listener(move |this, _: &image_view::ShowPreview, window, cx| {
                    this.open_image(ImageSource::File(path.clone()), true, window, cx)
                }),
            )
        });
        #[cfg(feature = "scenario")]
        let root = root.on_action(cx.listener(
            |this, _: &image_view::scenario::PreviewScenarioImage, window, cx| {
                let Some(path) = std::env::var_os("FLUX_SCENARIO_PREVIEW_IMAGE") else {
                    return;
                };
                let Ok(data) = fs::read(&path) else {
                    return;
                };
                let source = ImageSource::Bytes {
                    name: "image-1.png".to_string(),
                    media_type: "image/png".to_string(),
                    data: data.into(),
                };
                this.open_image(source, true, window, cx)
            },
        ));
        #[cfg(feature = "scenario")]
        let root = root.on_action(cx.listener(
            |this, _: &crate::media::image_popup::scenario::PreviewScenarioImages, window, cx| {
                if let Some((pictures, index)) = crate::media::image_popup::scenario::pictures() {
                    super::media::open_image_popup(this, pictures, index, window, cx)
                }
            },
        ));
        #[cfg(feature = "scenario")]
        let root = root.on_action(cx.listener(
            |this, _: &notifications_panel::demo::FillDemo, _, cx| {
                this.notification_center
                    .update(cx, notifications_panel::demo::fill)
            },
        ));
        root
    }
}
