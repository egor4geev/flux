//! Why there is nothing to debug, for people: what has happened, what to do about it, and the
//! debugger's own words.

mod structs {
    pub(super) mod failure;
}

mod enums {
    pub(super) mod way_out;
}

mod implementations {
    pub(super) mod explaining;
}

pub(crate) use enums::way_out::WayOut;
pub(crate) use implementations::explaining::failure;
pub(crate) use structs::failure::Failure;
