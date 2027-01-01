//! The list of icons: a name per SVG file of `assets/icons`.

/// List of icons: variant name → file `assets/icons/<file>.svg`.
macro_rules! icons {
    ($($name:ident => $file:literal),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum IconName {
            $($name),*
        }

        impl IconName {
            pub const ALL: &[IconName] = &[$(IconName::$name),*];

            /// The path gpui uses to request an icon from [`Assets`](crate::model::icons::structs::assets::Assets).
            pub fn path(self) -> &'static str {
                match self {
                    $(IconName::$name => concat!("icons/", $file, ".svg")),*
                }
            }

            /// The icon whose file is `icons/<name>.svg` ("refresh", "file-plus").
            pub fn from_file_name(name: &str) -> Option<IconName> {
                match name {
                    $($file => Some(IconName::$name),)*
                    _ => None,
                }
            }

            pub(in crate::model::icons) fn source(self) -> &'static [u8] {
                match self {
                    $(IconName::$name => include_bytes!(concat!("../../../../../../flux-app/assets/icons/", $file, ".svg"))),*
                }
            }
        }
    };
}

icons! {
    // Interface
    Archive => "archive",
    ArrowDown => "arrow-down",
    ArrowLeft => "arrow-left",
    ArrowRight => "arrow-right",
    ArrowUp => "arrow-up",
    ArrowUpRight => "arrow-up-right",
    Bell => "bell",
    Board => "board",
    Easel => "easel",
    Gallery => "gallery",
    PlaceMini => "place-mini",
    Bolt => "bolt",
    Bulb => "bulb",
    Branch => "branch",
    Bug => "bug",
    At => "at",
    Agent => "agent",
    Agents => "agents",
    Check => "check",
    CheckAll => "check-all",
    CheckCircle => "check-circle",
    Checklist => "checklist",
    ChatGpt => "chatgpt",
    Claude => "claude",
    CaseSensitive => "case-sensitive",
    Chat => "chat",
    ChevronDown => "chevron-down",
    ChevronLeft => "chevron-left",
    ChevronRight => "chevron-right",
    ChevronUp => "chevron-up",
    Clock => "clock",
    Close => "close",
    CollapseAll => "collapse-all",
    Command => "command",
    Commit => "commit",
    Copy => "copy",
    CornerDownRight => "corner-down-right",
    Diff => "diff",
    Dot => "dot",
    Download => "download",
    Error => "error",
    ExpandAll => "expand-all",
    Eye => "eye",
    File => "file",
    FilePlus => "file-plus",
    Filter => "filter",
    FindInFiles => "find-in-files",
    Flows => "flows",
    Forward => "forward",
    Fit => "fit",
    Flask => "flask",
    Folder => "folder",
    FolderOpen => "folder-open",
    FolderPlus => "folder-plus",
    Gauge => "gauge",
    Gemini => "gemini",
    GitLog => "git-log",
    Globe => "globe",
    Hand => "hand",
    Hash => "hash",
    Hidden => "hidden",
    History => "history",
    Image => "image",
    Info => "info",
    Keyboard => "keyboard",
    LayoutEditor => "layout-editor",
    LayoutPreview => "layout-preview",
    LayoutSplit => "layout-split",
    Lock => "lock",
    Logo => "logo",
    Menu => "menu",
    Merge => "merge",
    Minus => "minus",
    Moon => "moon",
    More => "more",
    Note => "note",
    Paperclip => "paperclip",
    Palette => "palette",
    Pause => "pause",
    Pencil => "pencil",
    Phone => "phone",
    Plan => "plan",
    Play => "play",
    Plug => "plug",
    Plus => "plus",
    Project => "project",
    Pull => "pull",
    Push => "push",
    Puzzle => "puzzle",
    Question => "question",
    Refresh => "refresh",
    Regex => "regex",
    Replace => "replace",
    ReplaceAll => "replace-all",
    Resume => "resume",
    Rollback => "rollback",
    Search => "search",
    Send => "send",
    Settings => "settings",
    Shield => "shield",
    Sidebar => "sidebar",
    SkipBack => "skip-back",
    SkipCircle => "skip-circle",
    SkipForward => "skip-forward",
    Slash => "slash",
    Smile => "smile",
    Sparkle => "sparkle",
    SplitDown => "split-down",
    SplitRight => "split-right",
    Star => "star",
    StarFilled => "star-filled",
    StepInto => "step-into",
    StepOut => "step-out",
    StepOver => "step-over",
    Stash => "stash",
    Stop => "stop",
    Sun => "sun",
    Swap => "swap",
    Tag => "tag",
    Terminal => "terminal",
    Transcribe => "transcribe",
    Trash => "trash",
    Unified => "unified",
    Update => "update",
    Volume => "volume",
    VolumeOff => "volume-off",
    Warning => "warning",
    WholeWord => "whole-word",
    XCircle => "x-circle",
    // The window buttons of the title bar on Windows (part 10.9): Windows' 10 × 10 glyphs, 1 px
    // lines, in the middle of the grid.
    WindowClose => "window-close",
    WindowMaximize => "window-maximize",
    WindowMinimize => "window-minimize",
    WindowRestore => "window-restore",
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::icons::agent_icon_name;

    #[test]
    fn chatgpt_uses_its_own_monochrome_mark() {
        let icon = agent_icon_name(&flux_agent::AgentIcon::ChatGpt);
        assert_eq!(icon.path(), "icons/chatgpt.svg");
    }

    #[test]
    fn icons_by_file_name() {
        assert_eq!(IconName::from_file_name("refresh"), Some(IconName::Refresh));
        assert_eq!(
            IconName::from_file_name("file-plus"),
            Some(IconName::FilePlus)
        );
        // File types are icons of the sets of file icons (plugins), not Flux's own.
        assert_eq!(IconName::from_file_name("file-rust"), None);
        assert_eq!(IconName::from_file_name("puzzle"), Some(IconName::Puzzle));
        assert_eq!(IconName::from_file_name("nothing"), None);
        for icon in IconName::ALL {
            let name = icon
                .path()
                .strip_prefix("icons/")
                .unwrap()
                .strip_suffix(".svg")
                .unwrap();
            assert_eq!(IconName::from_file_name(name), Some(*icon));
        }
    }
}
