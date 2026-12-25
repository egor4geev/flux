use gpui::{AnyElement, AnyView, App, Context, Window};

use crate::frame::model::settings_view::Section;
use crate::frame::ui::settings_view::SettingsView;

/// How a page is drawn. The page's [`Section`] comes along: an agent's page and a plugin's are drawn
/// by one function each.
#[derive(Clone, Copy)]
pub(in crate::frame::ui::settings_view) enum Body {
    /// By the window itself, from what it keeps.
    Drawn(fn(&mut SettingsView, &Section, &mut Window, &mut Context<SettingsView>) -> AnyElement),
    /// By a view of its own.
    View {
        /// Made when the page is first shown and kept while Settings are open.
        make: fn(&mut SettingsView, &Section, &mut Window, &mut Context<SettingsView>) -> AnyView,
        /// The page came into sight or left it (Settings closed too): what it does only in sight
        /// starts and stops.
        shown: fn(&AnyView, bool, &mut App),
    },
}
