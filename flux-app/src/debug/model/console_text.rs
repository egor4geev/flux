//! The console as text for a terminal's screen: who says a line is told by its color.

mod structs {
    pub(super) mod written;
}

mod enums {
    pub(super) mod voice;
}

mod implementations {
    pub(super) mod writing;
}

pub(crate) use enums::voice::Voice;
pub(crate) use structs::written::Written;
