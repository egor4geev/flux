/// A line of the list: a file's header or a place, by its row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    File(usize),
    Place(usize),
}
