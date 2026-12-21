use crate::base::input_dialog::InputDialog;
use crate::{PluginReport, PluginStore};
use flux_plugin::automation::{AutomationCall, AutomationReply};
use gpui::{AnyWindowHandle, App, Context, Entity, SharedString, Window};
use std::sync::mpsc::Sender;

pub type BuildInput = Box<dyn FnOnce(&mut Window, &mut Context<InputDialog>) -> InputDialog>;
pub type ProjectReply = Sender<Result<u64, String>>;

/// Application callbacks installed before any plugin service starts.
pub struct PluginHost {
    pub store: fn(AnyWindowHandle, &App) -> Option<Entity<PluginStore>>,
    pub project_window: fn(&str, ProjectReply, &mut App),
    pub toggle_input: fn(BuildInput, &mut Window, &mut App),
    pub reveal: fn(SharedString, &mut Window, &mut App),
    pub report: fn(&PluginReport, &mut App),
    pub service_started: fn(&str, &mut App),
    pub automation: fn(&str, AutomationCall, Option<Sender<AutomationReply>>, &mut App),
}
