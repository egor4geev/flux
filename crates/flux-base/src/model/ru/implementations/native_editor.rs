//! Release 0.10.0: the editor and its tabs (part 4V).

pub(super) const STRINGS: &[(&str, &str)] = &[
    // --- The menus of the editor and of a tab, the strip's "…" ---
    ("Other Actions…", "Другие действия…"),
    ("Unpin Tab", "Открепить вкладку"),
    ("Pin Tab", "Закрепить вкладку"),
    ("Find in File", "Найти в файле"),
    ("Show Problems", "Показать проблемы"),
    ("Hide Problems", "Скрыть проблемы"),
    ("Path to File", "Путь к файлу"),
    ("Toggle Path To File", "Показать или скрыть путь к файлу"),
    ("Editor Settings…", "Настройки редактора…"),
    ("Actions", "Действия"),
    (
        "The folders of the open file under the tabs.",
        "Папки открытого файла под вкладками.",
    ),
    ("New File…", "Новый файл…"),
    // --- The forms and lists at the caret ---
    ("Looking for places…", "Ищу места…"),
    ("More actions", "Ещё действия"),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[
    // --- Unsaved changes ---
    (
        "Save changes in {n} file?",
        [
            "Сохранить изменения в {n} файле?",
            "Сохранить изменения в {n} файлах?",
            "Сохранить изменения в {n} файлах?",
        ],
    ),
    // --- The forms and lists at the caret ---
    (
        "The file has {n} line",
        [
            "Строк в файле — {n}",
            "Строк в файле — {n}",
            "Строк в файле — {n}",
        ],
    ),
    ("{n} place", ["{n} место", "{n} места", "{n} мест"]),
];
