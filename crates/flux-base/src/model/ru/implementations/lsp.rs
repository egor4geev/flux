//! Language servers: server status, diagnostics, and their commands.

pub(super) const STRINGS: &[(&str, &str)] = &[
    // Server status in the status bar.
    ("Starting…", "Запуск…"),
    ("{0} stopped", "{0} остановлен"),
    ("Restarting {0}…", "Перезапуск {0}…"),
    ("{0} is not installed", "{0} не установлен"),
    ("Installing {0}…", "Установка {0}…"),
    ("Couldn't install {0}", "Не удалось установить {0}"),
    // Why a server can't be installed (the installer's messages).
    ("Needs Go", "Нужен Go"),
    ("Needs Python", "Нужен Python"),
    (
        "No connection. Check the network and try again",
        "Нет связи. Проверьте сеть и попробуйте ещё раз",
    ),
    (
        "Can't save the download. Check the free disk space and try again",
        "Не удалось сохранить скачанное. Проверьте, есть ли место на диске, и попробуйте ещё раз",
    ),
    (
        "The archive has files outside of its own folder",
        "В архиве есть файлы, которые попали бы мимо его папки",
    ),
    ("The archive is too large", "Архив слишком большой"),
    (
        "The archive is damaged: it has a file twice",
        "Архив повреждён: один файл в нём дважды",
    ),
    (
        "Can't be installed on this system",
        "Не устанавливается в этой системе",
    ),
    ("Flux can't install it", "Flux не умеет его устанавливать"),
    ("Installation canceled", "Установка отменена"),
    (
        "No language server for this file",
        "Для этого файла нет языкового сервера",
    ),
    // Diagnostics.
    ("Error", "Ошибка"),
    ("Warning", "Предупреждение"),
    ("Info", "Сведения"),
    ("Hint", "Подсказка"),
    ("No problems", "Проблем нет"),
    (
        "Errors: {0} · Warnings: {1}",
        "Ошибок: {0} · Предупреждений: {1}",
    ),
    // Command palette: sections and commands.
    ("Language Server", "Языковой сервер"),
    ("Restart", "Перезапустить"),
    ("Diagnostics", "Диагностика"),
    ("Next Problem", "Следующая проблема"),
    ("Previous Problem", "Предыдущая проблема"),
];
