/// The enums, one per file.
mod enums {
    pub(super) mod player;
}
/// The methods of the type above, named as its file.
mod implementations {
    mod player;
}

pub(crate) use enums::player::Player;
