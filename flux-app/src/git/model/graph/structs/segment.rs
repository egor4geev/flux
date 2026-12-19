/// A line in half a row: from lane `from` to lane `to`, in the color of lane number `color`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Segment {
    pub from: u32,
    pub to: u32,
    pub color: u32,
}
