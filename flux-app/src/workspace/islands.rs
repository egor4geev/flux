/// The enums, one per file.
mod enums {
    pub(super) mod bottom_tool;
    pub(super) mod left_tool;
    pub(super) mod right_tool;
    pub(super) mod side;
}
/// The structs, one per file.
mod structs {
    pub(super) mod island_frame;
    pub(super) mod island_glide;
    pub(super) mod island_look;
}
/// The code: the glide and the look of an island, its slot, the window's islands and their tools.
mod implementations {
    mod island_glide;
    mod island_look;
    pub(super) mod island_slot;
    mod workspace;
}

pub(super) use enums::bottom_tool::BottomTool;
pub(super) use enums::left_tool::LeftTool;
pub(super) use enums::right_tool::RightTool;
pub(super) use enums::side::Side;
pub(super) use implementations::island_slot::island_slot;
pub(super) use structs::island_frame::IslandFrame;
pub(super) use structs::island_glide::IslandGlide;
pub(super) use structs::island_look::IslandLook;
