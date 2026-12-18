use std::path::{Path, PathBuf};

use gpui::{
    AnyElement, App, ClickEvent, Context, EntityId, FontWeight, MouseButton, Pixels, SharedString,
    div, prelude::*, px,
};

use super::{TabItem, Workspace, document_name, tilde};
use crate::base::icons::{FileIcon, IconName, file_icon, icon};
use crate::base::theme::{Theme, UiColors};
use crate::base::ui::{self, RADIUS_MD};
use crate::i18n::tr;

pub(super) const TAB_HEIGHT: f32 = 30.;

/// Long file and directory names on a tab are shortened in the middle.
pub(super) const TAB_LABEL_MAX_CHARS: usize = 32;

/// Directory labels for tabs with identical file names: as many trailing components of the
/// directory path as needed to tell the file apart from its namesakes.
pub(super) fn tab_details(paths: &[Option<PathBuf>]) -> Vec<Option<String>> {
    let all: Vec<&Path> = paths.iter().flatten().map(PathBuf::as_path).collect();
    paths
        .iter()
        .map(|path| {
            let path = path.as_deref()?;
            let namesakes: Vec<&Path> = all
                .iter()
                .copied()
                .filter(|other| *other != path && other.file_name() == path.file_name())
                .collect();
            if namesakes.is_empty() {
                return None;
            }
            let depth = path.parent().map_or(0, |dir| dir.components().count());
            let distinct = |n: &usize| {
                namesakes
                    .iter()
                    .all(|o| dir_tail(o, *n) != dir_tail(path, *n))
            };
            let n = (1..=depth).find(distinct).unwrap_or(depth);
            Some(dir_tail(path, n).display().to_string())
        })
        .collect()
}

/// The last `n` components of the directory containing the file.
pub(super) fn dir_tail(path: &Path, n: usize) -> PathBuf {
    let dir: Vec<_> = path
        .parent()
        .map(|dir| dir.components().collect())
        .unwrap_or_default();
    dir[dir.len().saturating_sub(n)..].iter().collect()
}

pub(super) fn label(text: &str) -> gpui::Div {
    div()
        .whitespace_nowrap()
        .child(shorten(text, TAB_LABEL_MAX_CHARS))
}

/// Shortens in the middle: "start…end", so that both the beginning of the name and the extension
/// stay visible. The font is monospaced, so the character count is also the width. (gpui's own
/// ellipsis does not work here: in a scrollable strip the text width is unconstrained.)
pub(super) fn shorten(text: &str, max_chars: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max_chars {
        return text.to_string();
    }
    let head = (max_chars - 1) / 2;
    let tail = max_chars - 1 - head;
    let mut short: String = chars[..head].iter().collect();
    short.push('…');
    short.extend(&chars[chars.len() - tail..]);
    short
}

/// What the left of the status bar says, fading in whenever it changes (`crate::base::motion::FADE`):
/// keyed by `text`.
pub(super) fn status_text(text: &str, element: gpui::Div) -> AnyElement {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    crate::base::motion::Appear::fade().apply(("status-text", hasher.finish()), element)
}

/// The icon of a closed tab's ghost.
pub(super) enum FaceIcon {
    File(FileIcon),
    Glyph(IconName, gpui::Hsla),
    /// A plugin's own icon: the ghost keeps its room.
    Blank,
}

/// How a tab looks as a ghost when it closes (`crate::base::tab_strip::Face`): its icon and labels, in
/// the place of the tab's own, without the item (a closed document's editor is released at once).
pub(super) fn tab_face(
    item: &TabItem,
    active: bool,
    detail: &Option<String>,
    ui: UiColors,
    cx: &App,
) -> crate::base::tab_strip::Face {
    let (glyph, title, kind) = match item {
        TabItem::Editor(editor) => {
            let document = &editor.read(cx).document;
            let icon = FaceIcon::File(file_icon(&document.display_name(), &ui));
            (icon, document_name(document), None)
        }
        TabItem::Terminal(group) => (
            FaceIcon::Glyph(IconName::Terminal, ui.green),
            group.read(cx).title(cx).to_string(),
            None,
        ),
        TabItem::Diff(view) => {
            let view = view.read(cx);
            let icon = match view.proposal_icon() {
                Some(glyph) => FaceIcon::Glyph(glyph, ui.accent_text),
                None => FaceIcon::Glyph(IconName::Diff, ui.vcs_modified),
            };
            let kind = (!view.is_proposal()).then(|| tr("diff").to_string());
            (icon, view.title().to_string(), kind)
        }
        TabItem::Merge(view) => (
            FaceIcon::Glyph(IconName::Merge, ui.vcs_conflict),
            view.read(cx).title().to_string(),
            Some(tr("merge").to_string()),
        ),
        TabItem::Log(view) => (
            FaceIcon::Glyph(IconName::History, ui.accent),
            view.read(cx).title().to_string(),
            None,
        ),
        TabItem::Claude(chat) => {
            let session = chat.read(cx).session().read(cx);
            let desc = session.descriptor();
            let color = if active {
                crate::base::icons::agent_brand_color(desc, ui)
            } else {
                ui.dim
            };
            let is_draft = session.is_draft();
            let title = if is_draft {
                tr("New session").to_string()
            } else {
                session.title().to_string()
            };
            let kind = is_draft.then(|| desc.name.clone());
            (
                FaceIcon::Glyph(crate::base::icons::agent_icon_name(&desc.icon), color),
                title,
                kind,
            )
        }
        TabItem::Image(view) => {
            let title = view.read(cx).title().to_string();
            (FaceIcon::File(file_icon(&title, &ui)), title, None)
        }
        TabItem::Plugin(_, view) => (FaceIcon::Blank, view.read(cx).title().to_string(), None),
    };
    let detail = detail.clone().or(kind);
    let glyph = std::rc::Rc::new(glyph);
    std::rc::Rc::new(move || {
        let glyph = match &*glyph {
            FaceIcon::File(file) => file.render().size(px(14.)).into_any_element(),
            FaceIcon::Glyph(name, color) => div()
                .flex_none()
                .when(!active && *name == IconName::Gemini, |slot| {
                    slot.opacity(0.65)
                })
                .child(crate::base::icons::glyph(*name, *color, 14.))
                .into_any_element(),
            FaceIcon::Blank => div().flex_none().size(px(14.)).into_any_element(),
        };
        div()
            .size_full()
            .pl_2p5()
            .pr_1p5()
            .flex()
            .items_center()
            .gap_2()
            .border_1()
            .border_color(gpui::transparent_black())
            .text_color(if active { ui.foreground } else { ui.text_muted })
            .when(active, |face| face.font_weight(FontWeight::MEDIUM))
            .child(glyph)
            .child(label(&title))
            .children(
                detail
                    .as_deref()
                    .map(|detail| label(detail).text_color(ui.dim)),
            )
            .into_any_element()
    })
}

/// A tab: a rounded pill; the strip highlights the active one.
pub(super) fn tab_shell(id: EntityId, active: bool, ui: UiColors) -> gpui::Stateful<gpui::Div> {
    div()
        .id(("tab", id))
        .group("tab")
        .relative()
        .flex_none()
        .h(px(TAB_HEIGHT))
        .pl_2p5()
        .pr_1p5()
        .flex()
        .items_center()
        .gap_2()
        .rounded(px(RADIUS_MD))
        .border_1()
        .border_color(gpui::transparent_black())
        .text_color(if active { ui.foreground } else { ui.text_muted })
        // The active tab's highlight is the strip's, gliding from tab to tab
        // (`TabStrip::highlight`).
        .when(active, |el| el.font_weight(FontWeight::MEDIUM))
        .when(!active, |el| {
            el.hover(|style| style.bg(ui.hover).text_color(ui.foreground))
        })
}

/// Right edge of a tab: a dot in `dot`'s color (unsaved changes, a terminal's bell), "×" on hover
/// (always on an active tab without a dot). The dot pops in and shrinks away; under the pointer, it
/// and the "×" crossfade (`crate::base::motion`).
pub(super) fn close_button(
    item: TabItem,
    active: bool,
    dot: Option<gpui::Hsla>,
    cx: &Context<Workspace>,
) -> impl IntoElement {
    let ui = Theme::ui(cx);
    // The color the dot keeps while it shrinks away.
    let dot_color = dot.unwrap_or(match item {
        TabItem::Terminal(_) => ui.warning,
        TabItem::Plugin(..) => ui.accent,
        _ => ui.modified,
    });
    let hidden = dot.is_some() || !active;
    let close = div()
        .id("close")
        .group("tab-close")
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(ui::RADIUS_XS))
        .text_color(ui.dim)
        .hover(move |style| style.bg(ui.pressed).text_color(ui.foreground))
        // Clicking "×" must not activate the tab.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            this.close_item(item.clone(), window, cx)
        }))
        .child(
            icon(IconName::Close, ui.dim)
                .size(px(12.))
                .group_hover("tab-close", move |style| style.text_color(ui.foreground)),
        );
    div()
        .relative()
        .flex_none()
        .size(px(18.))
        .child(crate::base::tab_strip::dot(dot.is_some(), dot_color, "tab"))
        .child(crate::base::tab_strip::close_reveal(close, !hidden, "tab"))
}

/// The insertion point for a tab dropped at `x`: the number of tabs whose middle is to its left.
pub(super) fn insertion_index(centers: &[Pixels], x: Pixels) -> usize {
    centers.iter().filter(|center| **center < x).count()
}

/// Where a tab lands when moved from `from` to the insertion point `to` (counted before the move):
/// past its own slot, the points shift left by one.
pub(super) fn moved_index(from: usize, to: usize) -> usize {
    if to > from { to - 1 } else { to }
}

/// Details for terminal tabs (`None` for other tabs): those with the same process name get their
/// working directory's name, so that "zsh" and "zsh" can be told apart.
pub(super) fn terminal_details(
    terminals: &[Option<(SharedString, Option<PathBuf>)>],
) -> Vec<Option<String>> {
    terminals
        .iter()
        .map(|terminal| {
            let (title, cwd) = terminal.as_ref()?;
            let namesakes = terminals
                .iter()
                .flatten()
                .filter(|(other, _)| other == title)
                .count();
            if namesakes < 2 {
                return None;
            }
            let cwd = cwd.as_deref()?;
            Some(match cwd.file_name() {
                Some(_) if tilde(cwd) == "~" => "~".to_string(),
                Some(name) => name.to_string_lossy().into_owned(),
                None => cwd.display().to_string(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn details(paths: &[&str]) -> Vec<Option<String>> {
        let paths: Vec<Option<PathBuf>> = paths.iter().map(|p| Some(PathBuf::from(p))).collect();
        tab_details(&paths)
    }

    #[test]
    fn unique_names_have_no_detail() {
        assert_eq!(details(&["/a/main.rs", "/a/lib.rs"]), vec![None, None]);
    }

    #[test]
    fn namesakes_get_parent_dir() {
        assert_eq!(
            details(&["/x/core/lib.rs", "/x/app/lib.rs", "/x/app/main.rs"]),
            vec![Some("core".into()), Some("app".into()), None]
        );
    }

    #[test]
    fn same_parent_name_goes_deeper() {
        assert_eq!(
            details(&["/x/core/src/lib.rs", "/x/app/src/lib.rs"]),
            // Shown in the system's separators.
            ["core/src", "app/src"]
                .map(|dir| Some(flux_platform::PathStyle::NATIVE.native(dir).into_owned()))
                .to_vec()
        );
    }

    #[test]
    fn long_labels_are_shortened_in_the_middle() {
        assert_eq!(shorten("main.rs", 9), "main.rs");
        assert_eq!(shorten("abcdefghij.md", 9), "abcd…j.md");
        assert_eq!(shorten("абвгдеёжзий", 5), "аб…ий");
    }

    #[test]
    fn dropped_tabs_land_between_the_tabs_under_the_pointer() {
        let centers = [px(50.), px(150.), px(250.)];
        assert_eq!(insertion_index(&centers, px(10.)), 0);
        assert_eq!(insertion_index(&centers, px(120.)), 1);
        assert_eq!(insertion_index(&centers, px(400.)), 3);
        // A tab moved to the right skips its own slot; to the left, it lands right there.
        assert_eq!(moved_index(0, 2), 1);
        assert_eq!(moved_index(0, 3), 2);
        assert_eq!(moved_index(2, 0), 0);
        assert_eq!(moved_index(1, 1), 1);
    }

    #[test]
    fn terminal_tabs_with_the_same_process_show_their_directory() {
        let zsh = |dir: &str| Some((SharedString::from("zsh"), Some(PathBuf::from(dir))));
        let terminals = vec![
            zsh("/x/flux"),
            None,
            zsh("/x/crates"),
            Some(("cargo".into(), Some(PathBuf::from("/x/flux")))),
        ];
        assert_eq!(
            terminal_details(&terminals),
            vec![Some("flux".into()), None, Some("crates".into()), None]
        );
    }

    #[test]
    fn untitled_documents_are_ignored() {
        let paths = vec![None, Some(PathBuf::from("/a/lib.rs")), None];
        assert_eq!(tab_details(&paths), vec![None, None, None]);
    }
}
