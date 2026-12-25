//! The TODO tool window, a plugin bundled into Flux (`flux.todo`): the TODO and FIXME comments of
//! the project in the island on the left — grouped by file, with a jump to the place. The host searches
//! the project (`project.search`, the rules of Find in Files), so the plugin needs no permission to
//! read files. The results follow saves, the settings and the project; while the window is hidden
//! nothing is searched, and a stale result is refreshed when it shows again; while a search runs over
//! a result, the result stays.
//!
//! [`view`] draws it; [`model`] makes the items of what the search found.

mod model;
mod view;

use std::collections::HashSet;

use flux_plugin_api::host::project::{self, Query};
use flux_plugin_api::host::{editors, ui};
use flux_plugin_api::{
    CommandContext, Event, Plugin, Position, Range, UiEvent, log, notify, register_plugin, setting,
    storage, system, trf,
};

use model::File;

/// The tool window of the manifest.
const WINDOW: &str = "todo";
/// More matches than this are not shown: the summary says so.
const MAX_MATCHES: u32 = 5000;
/// Storage: the window shows the current file's items, not the project's.
const FILE_SCOPE: &str = "current-file";

/// Which TODO items the window shows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    Project,
    CurrentFile,
}

/// The last search.
enum Scan {
    /// Not searched yet.
    None,
    Done {
        files: Vec<File>,
        truncated: bool,
    },
    /// There is nothing to show.
    Failed(Problem),
}

/// Why there is nothing to show.
enum Problem {
    NoFolder,
    NoPatterns,
    /// The pattern at fault, when it is known, and what is wrong with it.
    BadPattern(Option<String>, String),
    /// The search itself failed.
    Other(String),
}

/// How `flux-search` names a mistake in a pattern.
const PARSE_ERROR: &str = "regex parse error: ";

struct Todo {
    scope: Scope,
    scan: Scan,
    /// A search runs, over the last result if there is one.
    searching: bool,
    /// The result is out of date (a save, new settings): search again when the window shows.
    stale: bool,
    shown: bool,
    root: Option<String>,
    /// The active document's absolute path: the Current File scope.
    active: Option<String>,
    /// Expand All and Collapse All give the tree a new id, so the rows' initial expansion applies
    /// again instead of the user's.
    generation: u32,
    /// Whether file rows start expanded.
    expanded: bool,
    /// The files the user folded, by their rows' keys: with any, the header offers to expand all.
    folded: HashSet<String>,
}

impl Plugin for Todo {
    fn new() -> Self {
        Todo {
            scope: match storage::get(FILE_SCOPE) {
                Some(true) => Scope::CurrentFile,
                _ => Scope::Project,
            },
            scan: Scan::None,
            searching: false,
            stale: true,
            shown: false,
            root: None,
            active: None,
            generation: 0,
            expanded: true,
            folded: HashSet::new(),
        }
    }

    fn activate(&mut self) {
        self.root = project::root();
        self.active = editors::active().and_then(|editor| editor.path);
        self.render();
    }

    fn run_command(&mut self, command: &str, _context: &CommandContext) {
        if command == "refresh" {
            self.stale = true;
            if self.shown {
                self.refresh();
            } else {
                // `tool-window-shown` comes next and finds the result stale.
                ui::show(WINDOW);
            }
        }
    }

    fn on_event(&mut self, event: Event) {
        match event {
            Event::ToolWindowShown(window) if window == WINDOW => {
                self.shown = true;
                if self.stale {
                    self.refresh();
                }
            }
            Event::ToolWindowHidden(window) if window == WINDOW => self.shown = false,
            Event::EditorSaved(_) | Event::SettingsChanged => self.invalidate(),
            Event::ProjectChanged(root) => {
                self.root = root;
                self.invalidate();
            }
            Event::ActiveEditorChanged(editor) => {
                self.active = editor.and_then(|editor| editor.path);
                if self.scope == Scope::CurrentFile {
                    self.render();
                }
            }
            Event::Ui(input) if input.window == WINDOW => self.on_ui(&input.element, input.event),
            _ => {}
        }
    }
}

impl Todo {
    /// Something changed what the search finds: search now if the window shows, later otherwise.
    fn invalidate(&mut self) {
        self.stale = true;
        if self.shown {
            self.refresh();
        }
    }

    /// Searches the project again.
    fn refresh(&mut self) {
        self.stale = false;
        self.searching = true;
        self.render();
        self.scan = self.search();
        self.searching = false;
        self.keep_folded();
        self.render();
    }

    fn search(&self) -> Scan {
        if self.root.is_none() {
            return Scan::Failed(Problem::NoFolder);
        }
        let patterns: Vec<String> = setting("patterns").unwrap_or_default();
        let Some(text) = model::pattern(&patterns) else {
            return Scan::Failed(Problem::NoPatterns);
        };
        let query = Query {
            text,
            case_sensitive: setting("case-sensitive").unwrap_or(false),
            whole_word: false,
            regex: true,
        };
        match project::search(&query, MAX_MATCHES) {
            Ok(result) => Scan::Done {
                files: model::group(
                    result
                        .files
                        .into_iter()
                        .map(|file| model::FileLines {
                            path: file.path,
                            lines: file
                                .lines
                                .into_iter()
                                .map(|line| model::Line {
                                    line: line.line,
                                    text: line.text,
                                    column_offset: line.column_offset,
                                    ranges: line.ranges,
                                })
                                .collect(),
                        })
                        .collect(),
                ),
                truncated: result.truncated,
            },
            Err(error) => {
                log::warn(&format!("search failed: {error}"));
                // flux-search names a mistake in a pattern this way; other errors are said as is.
                Scan::Failed(match error.strip_prefix(PARSE_ERROR) {
                    Some(reason) => self.bad_pattern(&patterns, reason),
                    None => Problem::Other(error),
                })
            }
        }
    }

    /// Which of the patterns the search can't read: they are searched for as one expression, so each
    /// is asked about alone (a mistake is told before any file is read).
    fn bad_pattern(&self, patterns: &[String], reason: &str) -> Problem {
        for pattern in patterns {
            let Some(text) = model::pattern(std::slice::from_ref(pattern)) else {
                continue;
            };
            let query = Query {
                text,
                case_sensitive: true,
                whole_word: false,
                regex: true,
            };
            if let Err(error) = project::search(&query, 1)
                && let Some(reason) = error.strip_prefix(PARSE_ERROR)
            {
                return Problem::BadPattern(Some(pattern.trim().to_string()), reason.to_string());
            }
        }
        Problem::BadPattern(None, reason.to_string())
    }

    fn on_ui(&mut self, element: &str, event: UiEvent) {
        match (element, event) {
            ("refresh", UiEvent::Clicked) => self.refresh(),
            ("expand-all", UiEvent::Clicked) => self.expand_all(true),
            ("collapse-all", UiEvent::Clicked) => self.expand_all(false),
            ("scope-project", UiEvent::Clicked) => self.set_scope(Scope::Project),
            ("scope-file", UiEvent::Clicked) => self.set_scope(Scope::CurrentFile),
            ("settings", UiEvent::Clicked) => system::open_settings(),
            (tree, UiEvent::Activated(key)) if tree.starts_with("items") => self.open(&key),
            (tree, UiEvent::Expanded((key, expanded))) if tree.starts_with("items") => {
                self.fold(key, !expanded)
            }
            _ => {}
        }
    }

    fn expand_all(&mut self, expanded: bool) {
        self.expanded = expanded;
        self.generation += 1;
        self.folded.clear();
        if !expanded && let Scan::Done { files, .. } = &self.scan {
            self.folded
                .extend(files.iter().map(|file| model::file_key(&file.path)));
        }
        self.render();
    }

    /// The user folded a file, or unfolded it: the header's button follows.
    fn fold(&mut self, key: String, folded: bool) {
        let before = self.folded.is_empty();
        match folded {
            true => self.folded.insert(key),
            false => self.folded.remove(&key),
        };
        if before != self.folded.is_empty() {
            self.render();
        }
    }

    /// Forgets the folded files the search doesn't find any more.
    fn keep_folded(&mut self) {
        if let Scan::Done { files, .. } = &self.scan {
            let keys: HashSet<String> = files
                .iter()
                .map(|file| model::file_key(&file.path))
                .collect();
            self.folded.retain(|key| keys.contains(key));
        }
    }

    fn set_scope(&mut self, scope: Scope) {
        if self.scope != scope {
            self.scope = scope;
            storage::set(FILE_SCOPE, &(scope == Scope::CurrentFile));
            self.render();
        }
    }

    /// Opens the place of a row: an item selects its match, a file opens as it was.
    fn open(&self, key: &str) {
        let (Some(root), Scan::Done { files, .. }) = (&self.root, &self.scan) else {
            return;
        };
        for file in files {
            let selection = if key == model::file_key(&file.path) {
                None
            } else if let Some(item) = file
                .items
                .iter()
                .find(|item| key == model::item_key(&file.path, item))
            {
                Some(Range {
                    start: Position {
                        line: item.line,
                        column: item.start,
                    },
                    end: Position {
                        line: item.line,
                        column: item.end,
                    },
                })
            } else {
                continue;
            };
            let path = model::absolute(root, &file.path);
            if let Err(error) = editors::open(&path, selection) {
                notify::error(&trf("Couldn't open {0}", &[&file.path]), Some(&error));
            }
            return;
        }
    }
}

register_plugin!(Todo);
