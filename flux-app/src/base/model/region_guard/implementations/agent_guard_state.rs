use gpui::App;

use crate::base::model::region_guard::Refusal;

pub(in crate::base::model::region_guard) type Waiter =
    Box<dyn FnOnce(Result<(), Refusal>, &mut App)>;
