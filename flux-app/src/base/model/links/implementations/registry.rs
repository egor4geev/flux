use gpui::App;

/// What a hovered link's tooltip does with its plugin's answer.
pub(in crate::base::model::links) type Answer = Box<dyn FnOnce(Option<String>, &mut App)>;
