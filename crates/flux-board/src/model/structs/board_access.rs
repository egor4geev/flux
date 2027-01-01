/// Sites the user always allows for one board, and for every board when they keep a common list.
/// The page can neither read nor change them.
#[derive(Default)]
pub struct BoardAccess {
    pub(in crate::model) sites: Vec<String>,
    /// `None`: every board has only a list of its own.
    pub(in crate::model) shared: Option<Vec<String>>,
}
