/// A part of the report, folded under its name on the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(in crate::app::ui::memory_settings) enum Part {
    Consists,
    Heap,
    Graphics,
    Programs,
    Plugins,
    Pictures,
    Grammars,
    Windows,
}
