/// How an accepted item replaces the word: up to the cursor (Enter) or the whole word (Tab).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::editor::ui::completion) enum Mode {
    Insert,
    Replace,
}
