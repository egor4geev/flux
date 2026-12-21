use crate::model::links::Link;

/// What a clickable range of a text does.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    /// A plugin's link.
    Plugin(Link),
    /// A web link: opens in the browser.
    Url(String),
}
