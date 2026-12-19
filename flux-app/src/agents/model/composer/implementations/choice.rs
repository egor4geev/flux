use crate::agents::model::composer::Choice;

impl<T: Clone + PartialEq> Choice<T> {
    pub(in crate::agents) fn shown(choice: &Option<Self>, reported: &T) -> T {
        match choice {
            Some(choice) if choice.reported == *reported => choice.value.clone(),
            _ => reported.clone(),
        }
    }
}

#[test]
fn a_new_report_supersedes_the_local_choice() {
    let choice = Some(Choice {
        value: "local",
        reported: "old",
    });
    assert_eq!(Choice::shown(&choice, &"old"), "local");
    assert_eq!(Choice::shown(&choice, &"new"), "new");
}
