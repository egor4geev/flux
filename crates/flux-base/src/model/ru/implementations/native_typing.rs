//! Release 0.10.0: the typing of an answer (part 2D).

pub(super) const STRINGS: &[(&str, &str)] = &[
    // The commands of the palette.
    ("Pause Typing", "Приостановить или продолжить печать"),
    ("Change Typing Speed", "Сменить скорость печати"),
    ("Show Whole Answer", "Показать ответ целиком"),
    ("Type Answer Again", "Повторить печать ответа"),
    // The settings.
    ("Typing an answer", "Печать ответа"),
    ("At once", "Сразу"),
    // The row under the answer.
    ("Show in Full", "Показать целиком"),
    ("Type Again", "Повторить печать"),
    ("0.5×", "0,5×"),
    ("1.5×", "1,5×"),
    ("Go on from the same letter", "Продолжить с той же буквы"),
    (
        "Hold the text; the agent goes on working",
        "Остановить текст; агент продолжит работать",
    ),
    ("Change the typing speed", "Сменить скорость печати"),
    ("Show the whole answer at once", "Сразу показать весь ответ"),
    (
        "Play the answer once more, only here",
        "Напечатать ответ ещё раз, только здесь",
    ),
    ("The answer is still coming", "Ответ ещё приходит"),
    ("The answer was cut short", "Ответ прерван"),
    ("The answer is complete", "Ответ получен целиком"),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[];
