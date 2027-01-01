use gpui::{Action, Context, Hsla};

use crate::base::icons::IconName;
use crate::debug::Debugger;

/// A button of the bar: what it does, and whether it can now.
pub(in crate::debug::ui::panel) struct BarCommand {
    pub(in crate::debug::ui::panel) id: &'static str,
    pub(in crate::debug::ui::panel) icon: IconName,
    pub(in crate::debug::ui::panel) color: Hsla,
    pub(in crate::debug::ui::panel) name: &'static str,
    /// Why it can't be pressed.
    pub(in crate::debug::ui::panel) unavailable: Option<&'static str>,
    pub(in crate::debug::ui::panel) action: Box<dyn Action>,
    pub(in crate::debug::ui::panel) run: fn(&mut Debugger, &mut Context<Debugger>),
}
