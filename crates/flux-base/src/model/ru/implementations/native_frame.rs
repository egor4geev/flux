//! Release 0.10.0: the title bar, the strips, the status bar, the notifications (part 1C).

pub(super) const STRINGS: &[(&str, &str)] = &[
    ("Restore Panel Layout", "Вернуть расположение панелей"),
    ("Toggle Sidebar", "Показать или скрыть боковую панель"),
    ("All Tools", "Все инструменты"),
    ("Top Left", "Слева вверху"),
    ("Bottom Left", "Слева внизу"),
    ("Top Right", "Справа вверху"),
    ("Bottom Right", "Справа внизу"),
    ("Hide from the Strip", "Скрыть с панели"),
    ("Show on the Strip", "Закрепить на панели"),
    ("Back to the Project", "Вернуться к проекту"),
    ("Hide the Side Panel", "Скрыть боковую панель"),
    ("Show the Side Panel", "Показать боковую панель"),
    ("Light Theme", "Светлая тема"),
    ("Dark Theme", "Тёмная тема"),
    ("Status Bar Items", "Строка состояния"),
    ("Customize the Status Bar", "Настроить строку состояния"),
    ("Spaces: {0}", "Пробелы: {0}"),
    ("Indented with Tabs", "Табуляция"),
    ("Go to Line", "Перейти к строке"),
    ("Git Branch", "Ветка Git"),
    ("Region Check", "Региональная проверка"),
    ("Agent at Work", "Активный агент"),
    ("Subscription Limits", "Лимиты подписок"),
    ("Plugins' Items", "Элементы плагинов"),
    ("Cursor Position", "Позиция курсора"),
    ("Indents", "Отступы"),
    ("Encoding", "Кодировка"),
    ("Line Endings", "Концы строк"),
    ("File Language", "Язык файла"),
    (
        "Notifications: Do Not Disturb",
        "Уведомления: «Не беспокоить»",
    ),
    ("Notifications: {0} new", "Уведомления, новых: {0}"),
    ("No limits received yet", "Лимиты ещё не получены"),
    (
        "No agent that is turned on has limits",
        "У включённых агентов нет лимитов",
    ),
    (
        "The limit is used up, resets {0}. Messages wait in the message field.",
        "Лимит исчерпан, сброс {0}. Сообщения подождут в поле ввода.",
    ),
    ("Do Not Disturb", "Не беспокоить"),
    (
        "Turn Off Do Not Disturb",
        "Включить всплывающие уведомления",
    ),
    (
        "Do Not Disturb: notifications gather here, no cards pop up.",
        "«Не беспокоить»: уведомления копятся здесь без всплывающих окон.",
    ),
    (
        "Agents' answers, results of Git operations and updates will appear here",
        "Здесь появятся ответы агентов, итоги операций Git и обновления",
    ),
    // The strips' commands in the palette.
    ("Launchpad", "Панели"),
    // The window of keys.
    ("Show or Hide the Agents", "Показать или скрыть агентов"),
    ("Send Now", "Отправить сразу"),
    ("Next Permission Mode", "Сменить режим разрешений"),
    ("Stop the Agent", "Остановить агента"),
    ("Git Menu", "Меню Git"),
    ("Find an action or a key", "Найти действие или клавишу"),
    ("Try another word.", "Попробуйте другое слово."),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[];
