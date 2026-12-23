//! What a selection list (`base::picker`) displays: the contract of its delegate.

use gpui::{AnyElement, Context, SharedString, Window};

use crate::i18n::tr;
use crate::icons::IconName;
use crate::picker::{PICKER_WIDTH, Picker, ROW_HEIGHT};

/// What the selection list displays. The delegate knows nothing about keys, selection, or
/// scrolling.
pub trait PickerDelegate: Sized + 'static {
    /// Placeholder text in the empty query field.
    fn placeholder(&self) -> SharedString;

    fn match_count(&self) -> usize;

    /// The query changed (and once at creation, with an empty query): recompute the matches. May be
    /// asynchronous: when ready, redraw the Picker (`cx.notify()` on it); the selected row stays
    /// within `match_count` on its own.
    fn update_matches(&mut self, query: &str, window: &mut Window, cx: &mut Context<Picker<Self>>);

    /// Enter or a click on row `index` (< `match_count`). The delegate itself closes the window
    /// with `cx.emit(DismissEvent)`, when and if needed: the palette first has to restore focus and
    /// dispatch the action.
    fn confirm(&mut self, index: usize, window: &mut Window, cx: &mut Context<Picker<Self>>);

    /// Content of row `index`; the Picker draws the background of the selected row and of the row
    /// under the mouse. Called only for visible rows, so anything needed for rendering can be
    /// computed lazily here (for example, the positions of matched characters).
    fn render_match(
        &mut self,
        index: usize,
        selected: bool,
        window: &mut Window,
        cx: &mut Context<Picker<Self>>,
    ) -> AnyElement;

    /// Left part of the footer: for example, "1234 files · indexing…".
    fn render_footer(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Picker<Self>>,
    ) -> Option<AnyElement> {
        None
    }

    /// Text shown instead of an empty list.
    fn empty_message(&self) -> SharedString {
        tr("No matches").into()
    }

    /// What the reader can do about an empty list, under [`Self::empty_message`].
    fn empty_detail(&self) -> SharedString {
        SharedString::default()
    }

    /// The icon before the query, also over the message of an empty list.
    fn query_icon(&self) -> IconName {
        IconName::Search
    }

    /// What Enter does: the label in the footer hint ("open", "run").
    fn confirm_label(&self) -> &'static str {
        tr("open")
    }

    /// The key context of the list: "Picker" plus the list's own name, for keys of its own.
    fn key_context(&self) -> &'static str {
        "Picker"
    }

    /// [`DeleteSelected`] on row `index`; lists that can't remove rows ignore it.
    ///
    /// [`DeleteSelected`]: crate::picker::DeleteSelected
    fn delete(&mut self, _index: usize, _window: &mut Window, _cx: &mut Context<Picker<Self>>) {}

    /// What ⌘⌫ does, for the footer hint; `None` — the list doesn't remove rows.
    fn delete_label(&self) -> Option<&'static str> {
        None
    }

    /// Row `index` can be selected and chosen: a group's heading can't (the keys and the mouse
    /// pass it by).
    fn selectable(&self, _index: usize) -> bool {
        true
    }

    /// The query field is shown; without it the list is a short menu (↑↓ ↵ Esc).
    fn searchable(&self) -> bool {
        true
    }

    /// The matches are still coming: a pulsing dot in the header (or in the empty list).
    fn loading(&self) -> bool {
        false
    }

    fn width(&self) -> f32 {
        PICKER_WIDTH
    }

    fn row_height(&self) -> f32 {
        ROW_HEIGHT
    }

    /// The footer with the key hints is shown.
    fn show_footer(&self) -> bool {
        true
    }

    /// The list has its place. One that waits for it (a plugin's picker above a status bar item
    /// not drawn yet) is laid out but not seen and takes no mouse; its query already takes the
    /// keys.
    fn placed(&self) -> bool {
        true
    }
}
