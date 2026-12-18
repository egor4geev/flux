use crate::agents::ui::composer::Choice;

impl<T: Clone + PartialEq> Choice<T> {
    pub(in crate::agents::ui::composer) fn shown(choice: &Option<Self>, reported: &T) -> T {
        match choice {
            Some(choice) if choice.reported == *reported => choice.value.clone(),
            _ => reported.clone(),
        }
    }
}
