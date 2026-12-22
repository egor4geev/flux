use gpui::App;

use crate::model::region_guard::Refusal;

pub(in crate::model::region_guard) type Waiter = Box<dyn FnOnce(Result<(), Refusal>, &mut App)>;
