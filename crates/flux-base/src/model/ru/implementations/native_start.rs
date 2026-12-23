//! Release 0.10.0: the start page, the empty editor, the landscapes (part 1D).

pub(super) const STRINGS: &[(&str, &str)] = &[
    // The command and the Window menu's item (`workspace::ShowHome`).
    ("Start Page", "Стартовый экран"),
    ("Back to the Project", "Вернуться к проекту"),
    // The card of the task.
    (
        "Describe a task for the agent…",
        "Опишите задачу для агента…",
    ),
    ("Project of the task", "Проект для задачи"),
    ("Agent of the task", "Агент для задачи"),
    ("Another Folder…", "Другая папка…"),
    ("No Project", "Без проекта"),
    ("Connect {0}…", "Подключить {0}…"),
    ("Looking for agents…", "Ищем агентов…"),
    ("Starting the chat…", "Открываем чат…"),
    ("Folder not found", "Папка не найдена"),
    (
        "{0} has reached its limit. It resets {1}.",
        "Лимит {0} исчерпан. Обновится {1}.",
    ),
    (
        "{0} isn’t ready. Check it in Settings → Agents.",
        "Агент {0} не готов. Проверьте его в «Настройки → Агенты».",
    ),
    (
        "The project’s window didn’t open",
        "Не удалось открыть окно проекта",
    ),
    // The lists.
    ("Projects", "Проекты"),
    ("No chats yet", "Чатов пока нет"),
    (
        "Describe a task above: the first chat will appear here.",
        "Опишите задачу выше — первый чат появится здесь.",
    ),
    ("No recent projects", "Недавних проектов нет"),
    (
        "Open a folder with code: it will be here next time.",
        "Откройте папку с кодом — в следующий раз она будет здесь.",
    ),
    ("Open in New Window", "Открыть в новом окне"),
    ("Pin", "Закрепить"),
    ("Unpin", "Открепить"),
    // The empty editor.
    ("Open File", "Открыть файл"),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[];
