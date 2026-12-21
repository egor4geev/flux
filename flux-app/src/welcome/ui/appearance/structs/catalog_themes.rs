use std::collections::{HashMap, HashSet};

use gpui::SharedString;

use crate::base::theme::Theme;

/// The catalog's themes not installed yet, their colors read from their packages for the cards; and
/// the installs started from here.
#[derive(Default)]
pub(in crate::welcome::ui::appearance) struct CatalogThemes {
    /// The themes of a plugin's package, by plugin id.
    pub(in crate::welcome::ui::appearance) themes: HashMap<String, Vec<Theme>>,
    /// Packages being read, by plugin id; a package that couldn't be read stays here (its cards
    /// are drawn in the base colors of their appearance).
    pub(in crate::welcome::ui::appearance) started: HashSet<String>,
    /// Why an install from the guide failed, by plugin id (until it is tried again).
    pub(in crate::welcome::ui::appearance) failed: HashMap<String, SharedString>,
    /// The catalog was asked for (once per process: asking touches the catalog's global, whose
    /// observers — the Marketplace — redraw).
    pub(in crate::welcome::ui::appearance) asked: bool,
}
