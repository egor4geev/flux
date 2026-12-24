//! Release 0.10.0: the terminal (part 4G).

pub(super) const STRINGS: &[(&str, &str)] = &[
    // The header, the menus.
    ("Find in Output", "Поиск в выводе"),
    ("Interrupt “{0}”", "Прервать «{0}»"),
    // Titles of commands in the palette.
    ("Show Menu", "Показать меню"),
    ("Rename Tab", "Переименовать вкладку"),
    // The name of a tab.
    ("Tab name", "Название вкладки"),
    (
        "An empty name brings the program’s name back",
        "Пустое название вернёт имя программы",
    ),
    // The question before running commands are terminated.
    ("Still running: {0}.", "Ещё работают: {0}."),
    // A terminal that didn't start.
    ("The folder {0} is gone", "Папки {0} больше нет"),
    ("There is no file {0}", "Файла {0} нет"),
    ("No permission to run {0}", "Нет прав на запуск {0}"),
    // The search.
    ("Find in terminal", "Найти в терминале"),
    ("Invalid expression: {0}", "Некорректное выражение: {0}"),
    ("Invalid expression", "Некорректное выражение"),
    ("unclosed group", "скобка не закрыта"),
    ("unopened group", "скобка не открыта"),
    ("unclosed character class", "нет закрывающей ]"),
    ("repetition operator missing expression", "нечего повторять"),
    ("unclosed counted repetition", "нет закрывающей }"),
    ("invalid character class range", "неверный диапазон в [ ]"),
    ("incomplete escape sequence", "оборвано после \\"),
    (
        "unrecognized escape sequence",
        "неизвестная последовательность с \\",
    ),
    ("the expression is too large", "выражение слишком большое"),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[];
