use crate::welcome::ui::guide::Tour;

impl Tour {
    pub const ALL: [Tour; 5] = [
        Tour::Search,
        Tour::Code,
        Tour::Git,
        Tour::Agents,
        Tour::Windows,
    ];
}
