//! Release 0.10.0: the diff, the conflicts and the blame (part 4D).

pub(super) const STRINGS: &[(&str, &str)] = &[
    // The conflicts.
    ("before {0}", "до {0}"),
    ("No file", "Нет файла"),
    ("Open the merge", "Открыть слияние"),
    ("Go to Commit", "К коммиту"),
    ("Resolved: {0}", "Разрешено: {0}"),
    (
        "Commit to finish the merge.",
        "Закоммитьте, чтобы завершить слияние.",
    ),
    ("The operation can go on.", "Можно продолжить операцию."),
    (
        "The stash is kept: delete it when you no longer need it.",
        "Stash сохранён: удалите его, когда он станет не нужен.",
    ),
    (
        "The file is binary: take one side whole.",
        "Файл двоичный: примите одну из сторон целиком.",
    ),
    (
        "One side deleted the file: take either side whole.",
        "Одна сторона удалила файл: примите любую сторону целиком.",
    ),
    (
        "Only one side has the file under this name: take that side to keep it.",
        "Файл с таким именем есть только на одной стороне: примите её, чтобы оставить файл.",
    ),
    (
        "Both sides renamed the file: the old name goes with either.",
        "Обе стороны переименовали файл: прежнего имени не будет в любом случае.",
    ),
    // The annotations and the change's card.
    ("Not committed", "Не закоммичено"),
    ("File History", "История файла"),
    ("New lines", "Новые строки"),
    ("Jan", "янв."),
    ("Feb", "февр."),
    ("Mar", "мар."),
    ("Apr", "апр."),
    ("Jun", "июн."),
    ("Jul", "июл."),
    ("Aug", "авг."),
    ("Sep", "сен."),
    ("Oct", "окт."),
    ("Nov", "нояб."),
    ("Dec", "дек."),
    // The merge.
    ("Everything is resolved", "Всё разрешено"),
    ("Resolve Simple", "Разрешить простые"),
    (
        "Take the changes of one side and merge the conflicts of different words",
        "Принять изменения одной стороны и слить конфликты, где изменены разные слова",
    ),
    ("Accept the Change on the Left", "Принять изменение слева"),
    ("Accept the Change on the Right", "Принять изменение справа"),
    ("Accept Left Side", "Принять левую сторону"),
    ("Accept Right Side", "Принять правую сторону"),
    ("The file is binary", "Файл двоичный"),
    (
        "Only the left side has the file",
        "Файл есть только на левой стороне",
    ),
    (
        "Only the right side has the file",
        "Файл есть только на правой стороне",
    ),
    (
        "The conflict in the file {0} will remain.",
        "Конфликт в файле {0} останется.",
    ),
    ("Save the result?", "Сохранить результат?"),
    ("Overwrite the file?", "Перезаписать файл?"),
    ("Overwrite", "Перезаписать"),
    (
        "{0} changed on disk while the merge was open.",
        "{0} изменился на диске, пока слияние было открыто.",
    ),
    (
        "The conflict in {0} was resolved elsewhere",
        "Конфликт в {0} решили в другом месте",
    ),
    (
        "The file stays as it was resolved there. What you chose in the merge window was not written.",
        "Файл остался таким, каким его там сделали. Выбранное в окне слияния не записано.",
    ),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[
    (
        "{n} change without a decision",
        [
            "{n} изменение без решения",
            "{n} изменения без решения",
            "{n} изменений без решения",
        ],
    ),
    (
        "{n} change is left without a decision.",
        [
            "{n} изменение осталось без решения.",
            "{n} изменения остались без решения.",
            "{n} изменений остались без решения.",
        ],
    ),
    (
        "{n} change resolved",
        [
            "Разрешено {n} изменение",
            "Разрешено {n} изменения",
            "Разрешено {n} изменений",
        ],
    ),
];
