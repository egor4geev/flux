//! Release 0.10.0: the message field (part 2D).

pub(super) const STRINGS: &[(&str, &str)] = &[
    // What the empty field says while the agent waits.
    (
        "Answer {0} above, or say what to do instead",
        "Ответьте {0} выше или напишите, что сделать вместо этого",
    ),
    (
        "Approve the plan above, or say what to change",
        "Одобрите план выше или напишите, что изменить",
    ),
    (
        "Choose an answer above, or write your own",
        "Выберите ответ выше или напишите свой",
    ),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[];
