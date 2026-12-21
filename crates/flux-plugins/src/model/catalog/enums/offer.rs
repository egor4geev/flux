/// What the catalog offers for a plugin, compared with what is installed.
#[derive(Debug, Clone, PartialEq)]
pub enum Offer {
    Install,
    /// A newer version than the installed one.
    Update {
        from: String,
    },
    /// The installed version (as new as the catalog's, or newer).
    Installed {
        version: String,
    },
    /// Under development: the author's folder wins, the catalog doesn't touch it.
    Development,
    /// Built for a plugin API this Flux doesn't run.
    Incompatible,
}
