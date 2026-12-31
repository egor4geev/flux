//! Russian translations for what the agents run and debug in the window: the cards that ask about it,
//! the strip in the console, the note of a chat closed to it (0.12.0-beta.4).

pub(super) const STRINGS: &[(&str, &str)] = &[
    (
        "The agent asks to run a program",
        "Агент запрашивает запуск программы",
    ),
    (
        "The agent asks to run tests",
        "Агент запрашивает запуск тестов",
    ),
    (
        "The agent asks to start the debugger",
        "Агент запрашивает запуск отладчика",
    ),
    (
        "The agent asks to attach the debugger to a program",
        "Агент запрашивает подключение отладчика к программе",
    ),
    (
        "The agent asks to evaluate an expression",
        "Агент запрашивает вычисление выражения",
    ),
    (
        "The agent asks for a breakpoint that runs code",
        "Агент запрашивает точку останова, которая выполняет код",
    ),
    ("Allow Once", "Разрешить один раз"),
    ("Allow in This Session", "Разрешить в этой сессии"),
    ("Runs before it", "Перед запуском"),
    ("Line", "Строка"),
    ("Stack frame", "Фрейм стека"),
    ("Will be stopped", "Будет остановлено"),
    (
        "In this session: this command again, as long as it stays the same",
        "В этой сессии: эта же команда, пока она не изменится",
    ),
    (
        "In this session: any tests with {0}",
        "В этой сессии: любые тесты через {0}",
    ),
    (
        "In this session: any expressions until this debugging ends",
        "В этой сессии: любые выражения, пока идёт эта отладка",
    ),
    (
        "Debugging is yours again: go on from where the program stands.",
        "Отладка снова твоя: продолжай с того места, где стоит программа.",
    ),
];
