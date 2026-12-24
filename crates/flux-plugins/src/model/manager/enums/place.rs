use flux_plugin::catalog::Category;
use gpui::SharedString;

/// Where a link to the Plugins page leads.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Place {
    /// The catalog, on a category.
    Category(Option<Category>),
    /// A plugin of the catalog that isn't installed.
    Offered(SharedString),
    /// An installed plugin.
    Installed(SharedString),
    /// The list of the installed ones: a parameter or a button of the page.
    List,
}
