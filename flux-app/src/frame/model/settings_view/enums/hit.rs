use crate::base::params::{Extra, Param};

/// One answer of the search of Settings.
pub(in crate::frame) enum Hit {
    /// The page itself.
    Page,
    Param(Box<Param>),
    /// What a page shows besides its parameters.
    Extra(Extra),
}
