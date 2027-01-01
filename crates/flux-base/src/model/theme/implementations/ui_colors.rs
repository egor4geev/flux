//! The interface's colors: the list of tokens, and the struct made of it.

use gpui::{Hsla, Rgba};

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
    // changed words inside a block (a stronger background). What the new text has is green, what the
    // old one had is red, a modified block's marker in the gutter is blue. ---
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
    /// Nothing is drawn in it since 0.10.0, where annotations have no background. Themes name it, and a
    /// theme with an unknown token doesn't load.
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

    /// The color of a label on a solid accent fill (a primary button): [`Self::label_on`] it.
    pub fn accent_label(&self) -> Hsla {
        self.label_on(self.accent)
    }

    /// The color of a label on a solid `fill`: `on_accent`, unless the theme has one that doesn't read there — made for a
    /// knob or a tick, as Flux Night's — then black or white, whichever reads better.
    pub fn label_on(&self, fill: Hsla) -> Hsla {
        /// The least contrast of a large or bold text (WCAG).
        const LEAST: f32 = 3.;
        let against = |color: Hsla| contrast(color, fill);
        if against(self.on_accent) >= LEAST {
            return self.on_accent;
        }
        let (dark, light) = (Hsla::from(gpui::rgb(0x161717)), gpui::white());
        if against(dark) > against(light) {
            dark
        } else {
            light
        }
    }

    /// The color of a mark on a solid `fill`: its own `color`, or the one of a label there when the
    /// two are one color to the eye. In some themes the accent and what waits for the user are the
    /// same amber.
    pub fn mark_on(&self, color: Hsla, fill: Hsla) -> Hsla {
        /// Of the color wheel.
        const ALIKE: f32 = 0.08;
        /// A lighter shade of the same color is seen from this contrast on.
        const LEAST: f32 = 1.5;
        let apart = (color.h - fill.h).abs();
        let lost = apart.min(1. - apart) < ALIKE && contrast(color, fill) < LEAST;
        if lost { self.label_on(fill) } else { color }
    }
}

/// WCAG contrast of two opaque colors, 1 to 21.
pub(in crate::model::theme) fn contrast(one: Hsla, other: Hsla) -> f32 {
    let luminance = |color: Hsla| {
        let color = Rgba::from(color);
        let linear = |value: f32| match value <= 0.03928 {
            true => value / 12.92,
            false => ((value + 0.055) / 1.055).powf(2.4),
        };
        0.2126 * linear(color.r) + 0.7152 * linear(color.g) + 0.0722 * linear(color.b)
    };
    let (one, other) = (luminance(one), luminance(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::Appearance;
    use crate::model::theme::Theme;

    #[test]
    fn a_label_on_the_accent_reads() {
        for appearance in [Appearance::Dark, Appearance::Light] {
            let native = Theme::native(appearance).ui;
            assert_eq!(native.accent_label(), native.on_accent);
            for ui in [native, Theme::base(appearance).ui] {
                assert!(contrast(ui.accent_label(), ui.accent) >= 3.);
                assert!(contrast(ui.label_on(ui.error), ui.error) >= 3.);
            }
        }
    }

    #[test]
    fn a_mark_is_seen_on_a_fill_of_its_color() {
        let native = Theme::native(Appearance::Dark).ui;
        // Blue under amber is seen; blue under blue isn't, nor amber under an amber accent.
        assert_eq!(
            native.mark_on(native.warning, native.accent),
            native.warning
        );
        let label = native.accent_label();
        assert_eq!(native.mark_on(native.accent, native.accent), label);
        let amber = UiColors {
            accent: native.warning,
            ..native
        };
        assert_eq!(
            amber.mark_on(amber.warning, amber.accent),
            amber.accent_label()
        );
    }
}
