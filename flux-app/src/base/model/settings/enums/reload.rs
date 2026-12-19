use crate::base::model::settings::{FileError, Settings};

/// What reading `settings.json` again found ([`reload`](crate::base::model::settings::implementations::settings_file_io::reload)).
pub enum Reload {
    /// The same settings: Flux's own write, a save without changes.
    Unchanged,
    /// Other settings, now in use: the previous ones, to see what changed; `fixed` — the file
    /// couldn't be read before.
    Changed { old: Box<Settings>, fixed: bool },
    /// The file can't be read: the settings stay as they were. `new` — not the error known before.
    Invalid { error: FileError, new: bool },
}
