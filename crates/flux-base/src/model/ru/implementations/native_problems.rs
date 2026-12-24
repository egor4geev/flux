//! Release 0.10.0: Problems, Markdown and pictures (part 4E).

pub(super) const STRINGS: &[(&str, &str)] = &[
    // --- The Problems panel ---
    ("This File", "Этот файл"),
    ("No file is open", "Файл не открыт"),
    (
        "Open a file to see its problems.",
        "Откройте файл, чтобы увидеть его проблемы.",
    ),
    (
        "There are no errors or warnings in this file.",
        "В этом файле ошибок и предупреждений не найдено.",
    ),
    (
        "Open a file with code, and the language server will check the project.",
        "Откройте файл с кодом — языковой сервер проверит проект.",
    ),
    (
        "{0} is still checking the project.",
        "{0} ещё проверяет проект.",
    ),
    (
        "The language server is starting…",
        "Языковой сервер запускается…",
    ),
    ("Installing {0}… {1}%", "Установка {0}… {1} %"),
    ("{0} has stopped", "{0} остановился"),
    (
        "The list of problems will be back after a restart.",
        "Список проблем появится после перезапуска.",
    ),
    ("{0} couldn’t load the project", "{0} не загрузил проект"),
    ("{0} is turned off", "{0} выключен"),
    ("Turn On", "Включить"),
    (
        "The list of problems will be back once it starts.",
        "Список проблем появится после запуска.",
    ),
    ("{0} isn’t installed", "{0} не установлен"),
    (
        "Without it, the code of its files isn’t checked.",
        "Без него код в его файлах не проверяется.",
    ),
    // --- The strip over a file ---
    (
        "{0} has stopped. Hints and navigation don’t work for now.",
        "{0} остановился. Подсказки и навигация пока не работают.",
    ),
    // --- Commands ---
    ("Toggle Problems", "Показать или скрыть проблемы"),
    ("Copy Message", "Копировать текст"),
    ("Show Actions", "Показать действия"),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[];
