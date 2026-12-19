use crate::base::ui::tab_strip::Room;

impl Room {
    /// The room the tab at `index` (of `count`) makes for a tab that would land at `drop`.
    pub fn at(index: usize, count: usize, drop: Option<usize>) -> Self {
        match drop {
            Some(drop) if drop == index => Room::Before,
            Some(drop) if drop >= count && index + 1 == count => Room::After,
            _ => Room::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_room_is_before_the_landing_tab_or_after_the_last() {
        assert_eq!(Room::at(1, 3, Some(1)), Room::Before);
        assert_eq!(Room::at(0, 3, Some(1)), Room::None);
        assert_eq!(Room::at(2, 3, Some(3)), Room::After);
        assert_eq!(Room::at(1, 3, Some(3)), Room::None);
        assert_eq!(Room::at(1, 3, None), Room::None);
    }
}
