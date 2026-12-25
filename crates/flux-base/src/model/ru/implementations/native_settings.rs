//! Release 0.10.0: the window of Settings — its sections, the search, the changed parameters, the reset — and
//! the pages System, Notifications, Editor, Language Servers and Version Control (part 3A).

pub(super) const STRINGS: &[(&str, &str)] = &[
    // The groups of the sidebar.
    ("Basics", "Основные"),
    ("Coding", "Разработка"),
    ("Extensions", "Расширения"),
    // Pages.
    ("All Agents", "Все агенты"),
    ("Panels", "Панели"),
    // Values in words (`flux_base::params`): "Default: on".
    ("on", "включено"),
    ("off", "выключено"),
    ("not set", "не задано"),
    ("empty", "пусто"),
    // Rows of parameters (`flux_base::params`).
    (
        "Restore the default: {0}",
        "Вернуть значение по умолчанию: {0}",
    ),
    ("Show in its section", "Показать в разделе"),
    ("Decrease", "Меньше"),
    ("Increase", "Больше"),
    (
        "A whole number from {0} to {1}",
        "Целое число от {0} до {1}",
    ),
    // The window.
    ("Search settings", "Поиск настроек"),
    ("No such sections", "Подходящих разделов нет"),
    ("Changed", "Изменённые"),
    (
        "Show only the changed parameters",
        "Показать только изменённые параметры",
    ),
    ("Reset Section", "Сбросить раздел"),
    (
        "Can’t read settings.json — line {0}, column {1}.",
        "Не удалось прочитать settings.json — строка {0}, столбец {1}.",
    ),
    (
        "Can’t read settings.json.",
        "Не удалось прочитать settings.json.",
    ),
    (
        "Flux keeps the last settings it read and doesn’t write the file until it is fixed: what you change here lasts until you quit.",
        "Flux оставит прежние настройки и не будет записывать файл, пока его не исправят: изменения отсюда проживут до выхода.",
    ),
    // The search.
    ("Results", "Результаты"),
    ("“{0}” · {1}.", "«{0}» · {1}."),
    ("choose,", "выбирают,"),
    ("shows it in its section.", "показывает в разделе."),
    ("Open the section", "Открыть раздел"),
    (
        "Try another word or open a section on the left.",
        "Попробуйте другое слово или откройте раздел слева.",
    ),
    ("Clear the search", "Очистить поиск"),
    // The changed parameters and the reset.
    ("Changed Parameters", "Изменённые параметры"),
    ("Reset All", "Сбросить все"),
    ("All settings are as they came", "Все настройки стандартные"),
    (
        "The parameters you change will be listed here.",
        "Здесь появятся параметры, которые вы измените.",
    ),
    ("Show all sections", "Показать все разделы"),
    ("Reset the “{0}” section?", "Сбросить раздел «{0}»?"),
    ("Reset all settings?", "Сбросить все настройки?"),
    // System.
    (
        "Reopen projects on startup",
        "Открывать проекты при запуске",
    ),
    (
        "When the window already has another project.",
        "Когда в окне уже открыт другой проект.",
    ),
    ("startup restore session", "запуск восстановить сессия"),
    ("window", "окно"),
    ("Interface language", "Язык интерфейса"),
    (
        "Menus, windows and messages. Notifications already shown stay as they were.",
        "Меню, окна и сообщения. Уже показанные уведомления остаются как были.",
    ),
    ("After an update", "После обновления"),
    ("Show “What’s New”", "Показывать «Что нового»"),
    (
        "Once, after a new version is installed.",
        "Один раз после установки новой версии.",
    ),
    ("news release version", "новости выпуск версия"),
    // Notifications.
    (
        "Results of operations, errors and background tasks go to the Notifications window. A card in the corner shows them at once.",
        "Итоги операций, ошибки и фоновые задачи попадают в окно «Уведомления». Карточка в углу показывает их сразу.",
    ),
    ("quiet silence mute", "тишина звук выключить"),
    ("How they show", "Как показывать"),
    (
        "notifications group card journal",
        "уведомления группа карточка журнал",
    ),
    ("Show an example", "Показать пример"),
    (
        "An ordinary card goes away by itself. Errors and unfinished tasks stay until they are closed; a sticky card always does.",
        "Обычная карточка гаснет сама. Ошибки и незаконченные задачи держатся, пока их не закроют; липкая карточка — всегда.",
    ),
    ("Tests finished", "Тесты завершены"),
    (
        "This is how a notification looks.",
        "Так выглядит уведомление.",
    ),
    // Editor.
    ("Typing", "Набор текста"),
    ("Close brackets and quotes", "Закрывать скобки и кавычки"),
    (
        "Inserts the matching bracket or quote while typing, wraps a selection, and removes empty pairs with Backspace.",
        "Добавляет парную скобку или кавычку при наборе, оборачивает выделение и удаляет пустую пару по Backspace.",
    ),
    (
        "auto close pairs parentheses brackets quotes",
        "автозакрытие пары скобки кавычки",
    ),
    ("Soft-wrap these files", "Мягкий перенос в файлах"),
    (
        "Masks of file names, separated with semicolons: *.md, README.*. In other files long lines scroll.",
        "Маски имён через точку с запятой: *.md, README.*. В остальных файлах длинные строки прокручиваются.",
    ),
    (
        "Keep the line’s indent in its wrapped parts",
        "Сохранять отступ строки в перенесённых частях",
    ),
    (
        "Additional indent, in spaces",
        "Дополнительный отступ, в пробелах",
    ),
    (
        "Wrap signs only in the current line",
        "Знаки переноса — только в текущей строке",
    ),
    ("soft wrap long lines masks", "перенос строк маски"),
    (
        "{0} turns the wrap on or off in the current file. A commit message always wraps.",
        "{0} включает или выключает перенос в текущем файле. Сообщение коммита переносится всегда.",
    ),
    (
        "The accent of the light theme is checked on white",
        "Акцент светлой темы проверяем на белом",
    ),
    ("and on the silver frame.", "фоне и на серебристой рамке."),
    (
        "The dark theme keeps the same indents",
        "Тёмная тема сохраняет те же отступы",
    ),
    ("and the height of the lines.", "и высоту строк."),
    ("Side by side", "Рядом"),
    ("Markdown layout", "Раскладка Markdown"),
    (
        "How .md files open. Flux remembers the last choice.",
        "Как открываются файлы .md. Flux запоминает последний выбор.",
    ),
    ("preview side by side", "предпросмотр рядом"),
    (
        "Ask before closing a terminal",
        "Спрашивать перед закрытием терминала",
    ),
    (
        "When a command is still running in it.",
        "Когда в нём ещё работает команда.",
    ),
    ("console process", "консоль процесс"),
    ("Plugin suggestions", "Подсказки плагинов"),
    (
        "Don’t suggest plugins for these files",
        "Не предлагать плагины для расширений",
    ),
    (
        "The file types you chose “Ignore Extension” for come here.",
        "Сюда попадают расширения, для которых вы выбрали «Игнорировать расширение».",
    ),
    ("ignore extension", "игнорировать расширение"),
    // Language Servers.
    (
        "Flux starts the server for the language of an open file: errors, completion, go to definition.",
        "Flux запускает сервер языка открытого файла: ошибки, подсказки, переход к определению.",
    ),
    (
        "Install missing servers automatically",
        "Ставить недостающие серверы автоматически",
    ),
    ("Flux downloads them to {0}.", "Flux скачивает их в {0}."),
    (
        "language servers download lsp",
        "языковые серверы загрузка lsp",
    ),
    (
        "The command, the environment and the options of each server are in settings.json, under “lsp”.",
        "Команда, окружение и параметры каждого сервера хранятся в settings.json, в разделе «lsp».",
    ),
    ("Servers", "Серверы"),
    (
        "Servers installed on this Mac are used as they are. Those Flux installed can be updated or deleted here.",
        "Серверы, установленные на этом Mac, используются как есть. Поставленные Flux можно обновить или удалить здесь.",
    ),
    (
        "Language plugins bring them. Install one for your language.",
        "Их приносят языковые плагины. Установите плагин для своего языка.",
    ),
    ("{0} · language server", "{0} · языковой сервер"),
    ("install update turn off", "установить обновить выключить"),
    // Version Control.
    (
        "How to bring incoming commits",
        "Как приносить входящие коммиты",
    ),
    (
        "Local changes are stashed for the update and come back after it.",
        "Локальные изменения на время обновления уходят в stash и возвращаются после.",
    ),
    (
        "The Update Project command: {0}.",
        "Команда «Обновить проект» — {0}.",
    ),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[
    (
        "{n} match",
        ["{n} совпадение", "{n} совпадения", "{n} совпадений"],
    ),
    (
        "{n} parameter differs from its default.",
        [
            "{n} параметр отличается от значения по умолчанию.",
            "{n} параметра отличаются от значений по умолчанию.",
            "{n} параметров отличаются от значений по умолчанию.",
        ],
    ),
    (
        "{n} parameter goes back to its default. Your projects, chats, accounts and plugins stay.",
        [
            "Вернётся {n} параметр к значению по умолчанию. Проекты, чаты, вход в аккаунты и плагины останутся.",
            "Вернутся {n} параметра к значениям по умолчанию. Проекты, чаты, вход в аккаунты и плагины останутся.",
            "Вернутся {n} параметров к значениям по умолчанию. Проекты, чаты, вход в аккаунты и плагины останутся.",
        ],
    ),
];
