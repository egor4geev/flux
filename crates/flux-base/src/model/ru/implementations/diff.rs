//! The diff viewer.

pub(super) const STRINGS: &[(&str, &str)] = &[
    ("Previous Difference", "Предыдущее различие"),
    ("Next Difference", "Следующее различие"),
    ("No differences", "Различий нет"),
    ("Differences: {0}", "Различий: {0}"),
    ("Side by Side", "Рядом"),
    ("Unified", "Единый вид"),
    ("Jump to Source", "Перейти к исходнику"),
    ("HEAD · {0}", "HEAD · {0}"),
    ("Deleted", "Удалён"),
    ("New file", "Новый файл"),
    ("Rollback File…", "Откатить файл…"),
    ("Show Lines", "Показать строки"),
    // The command palette: the namespace chip and the titles of the viewer's actions.
    ("Diff", "Дифф"),
    ("Jump To Source", "Перейти к исходнику"),
    ("Revert Change", "Откатить изменение"),
    ("Toggle Unified", "Рядом / единый вид"),
    ("Include in Commit", "Включить в коммит"),
    // What is said instead of the texts.
    (
        "The sides have the same contents.",
        "Содержимое сторон совпадает.",
    ),
    ("Binary files differ", "Двоичные файлы различаются"),
    ("Binary file", "Двоичный файл"),
    (
        "The contents can’t be compared line by line.",
        "Содержимое не сравнить построчно.",
    ),
    ("The contents can’t be compared", "Содержимое не сравнить"),
    (
        "The file is binary or too large.",
        "Файл двоичный или слишком большой.",
    ),
    // Comparisons of revisions.
    ("The file doesn't exist in {0}", "В {0} этого файла нет"),
    (
        "The file doesn't exist in the working tree",
        "В рабочей копии этого файла нет",
    ),
    ("stash", "stash"),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[(
    "{n} unchanged line",
    [
        "{n} строка без изменений",
        "{n} строки без изменений",
        "{n} строк без изменений",
    ],
)];
