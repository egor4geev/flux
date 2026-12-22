use alacritty_terminal::index::Side as GridSide;

use crate::api::Side;

impl From<Side> for GridSide {
    fn from(side: Side) -> Self {
        match side {
            Side::Left => GridSide::Left,
            Side::Right => GridSide::Right,
        }
    }
}
