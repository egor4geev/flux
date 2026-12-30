/// Sites the user always allows for one board. The page can neither read nor change this list.
#[derive(Default)]
pub struct BoardAccess {
    pub(in crate::model) sites: Vec<String>,
}
