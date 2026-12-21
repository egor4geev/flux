/// How an accepted item replaces the word: up to the cursor (Enter) or the whole word (Tab).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Insert,
    Replace,
}
