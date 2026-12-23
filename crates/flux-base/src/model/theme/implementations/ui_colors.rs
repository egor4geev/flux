//! The interface's colors: the list of tokens, and the struct made of it.

use gpui::Hsla;

/// The UI color tokens, each by its name in a theme file: [`UiColors`] and the table of tokens
/// come from one list, so a theme file can name every token and nothing else.
macro_rules! ui_colors {
    ($($(#[$doc:meta])* $name:ident,)*) => {
        /// UI colors. `Copy`: read from the global theme as a single value.
        #[derive(Debug, Clone, Copy, PartialEq)]
        pub struct UiColors {
            $($(#[$doc])* pub $name: Hsla,)*

            // --- Git history (stage 6.3) ---
            /// The commit graph of the log: a lane's color by its number (wraps around).
            pub graph_lanes: [Hsla; 8],
        }

        /// The names of the tokens in a theme file's `[ui]`, besides `graph_lanes`.
        pub const UI_TOKENS: &[&str] = &[$(stringify!($name)),*];

        impl UiColors {
            /// The token named `name` in a theme file.
            pub(in crate::model::theme) fn token_mut(&mut self, name: &str) -> Option<&mut Hsla> {
                match name {
                    $(stringify!($name) => Some(&mut self.$name),)*
                    _ => None,
                }
            }

            /// Every token in one color: what a theme file fills in.
            pub(in crate::model::theme) fn filled(color: Hsla) -> Self {
                Self {
                    $($name: color,)*
                    graph_lanes: [color; 8],
                }
            }
        }
    };
}

ui_colors! {
    // --- Surfaces (glass). The alpha lets the blurred desktop show through. ---
    /// Window frame: the background under the islands, the title bar, and the status bar.
    frame,
    /// Colored glow of the frame (a gradient from the top-left corner).
    frame_glow,
    /// Island: a self-contained panel (the tree, the terminals, a tool window).
    island,
    /// The middle island: the background of the code, a chat, a diff, the empty editor. A theme that
    /// doesn't name it has `island` there.
    editor,
    island_border,
    /// Glass sheen along the top edge of an island and of a popover.
    sheen,
    /// Popovers: menus, pickers, project search, tooltips.
    elevated,
    elevated_border,
    shadow,
    /// The veil over the window under a question dialog.
    backdrop,
    /// Thin dividers inside the islands.
    divider,

    // --- Text ---
    foreground,
    /// Between the main text and the secondary: what is read, but isn't the point. A theme that
    /// doesn't name it has it between its `foreground` and `text_muted`.
    text_soft,
    /// Secondary text: paths, labels, inactive tabs.
    text_muted,
    /// Tertiary: line numbers, hints, placeholders.
    dim,
    text_disabled,

    // --- Interaction ---
    accent,
    /// Accent for text and icons on dark backgrounds (lighter than the main accent).
    accent_text,
    /// Accent background: an enabled toggle, an action icon.
    accent_soft,
    /// Text and icons on a solid accent fill: a checked box, a switch's knob.
    on_accent,
    hover,
    pressed,
    /// Selected list row while the list has focus.
    list_selected,
    /// Selected row without focus: the file of the active tab in the tree.
    list_selected_inactive,
    input_background,
    input_border,
    /// Border of a focused field and the ring around it.
    focus_border,
    focus_ring,
    /// The directory the dragged file is about to be dropped on (file tree).
    drop_target,
    /// A key in a shortcut hint.
    keycap,
    keycap_border,

    // --- States ---
    success,
    warning,
    error,
    info,
    /// Unsaved changes: the dot on a tab, the marker in the status bar.
    modified,

    // --- Editor ---
    current_line,
    selection,
    cursor,
    /// Matched characters in lists: fuzzy search, project search results.
    match_text,
    /// Background of the matches found in the text, and of the current match.
    search_match,
    search_match_active,

    // --- Version control: a file's change against HEAD (names in the tree, tabs, the commit
    // window), as JetBrains IDEs color them. ---
    vcs_modified,
    vcs_added,
    vcs_deleted,
    vcs_renamed,
    /// Not tracked: "Unversioned Files".
    vcs_untracked,
    vcs_conflict,

    // --- Diffs: markers in the editor's gutter (solid), blocks in the diff viewer (background),
    // changed words inside a modified block (a stronger background). Added is green, modified blue,
    // deleted gray, as in JetBrains IDEs. ---
    diff_added,
    diff_modified,
    diff_deleted,
    diff_added_bg,
    diff_modified_bg,
    diff_deleted_bg,
    diff_added_word,
    diff_modified_word,
    diff_deleted_word,
    /// The merge tool: a conflict (red, as in JetBrains IDEs), and a change already taken into the
    /// result (quieter than an open one).
    diff_conflict,
    diff_conflict_bg,
    diff_conflict_word,
    diff_resolved_bg,
    /// Annotations (blame): the gutter column's background for the newest commit of the file; older
    /// ones fade towards nothing.
    blame_recent,

    // --- Shade palette: meaning, not decoration (file types, categories, counters). ---
    blue,
    indigo,
    violet,
    pink,
    red,
    orange,
    amber,
    lime,
    green,
    teal,
    cyan,
    /// Directory icon.
    folder,
    /// Claude's own orange: its avatar in the chat (part 10.2).
    claude,
}

impl UiColors {
    /// Returns `color` with opacity `alpha`, for shade backgrounds (badges, icon tiles).
    pub fn tint(color: Hsla, alpha: f32) -> Hsla {
        Hsla { a: alpha, ..color }
    }
}
