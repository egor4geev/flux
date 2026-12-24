//! Release 0.10.0: Settings → Updates, Memory, Diagnostics and About (part 3E).

pub(super) const STRINGS: &[(&str, &str)] = &[
    // --- Updates ---
    ("Checking", "Проверка"),
    (
        "ota new version",
        "ota new version новая версия обновить релиз",
    ),
    (
        "beta stable release channel",
        "beta stable бета стабильный канал",
    ),
    ("Check for updates", "Проверить обновления"),
    ("Releases", "Выпуски"),
    (
        "The main things of this version, on one page",
        "Главное в этой версии на одной странице",
    ),
    // --- Memory ---
    ("With its programs", "С программами"),
    ("Copy Report", "Скопировать отчёт"),
    ("Windows and Uptime", "Окна и время работы"),
    ("Screen", "Экран"),
    ("Memory in the status bar", "Память в строке состояния"),
    (
        "ram megabytes heap",
        "ram megabytes heap мегабайты куча отчёт",
    ),
    // --- Diagnostics ---
    (
        "Whether what Flux works with is in order, and the facts for a bug report.",
        "Проверка окружения и сведения для сообщения о проблеме.",
    ),
    ("State", "Состояние"),
    ("Check Everything", "Проверить всё"),
    ("Settings file", "Файл настроек"),
    ("Reads fine", "Читается"),
    ("Can't be read", "Не читается"),
    ("Error on line {0}", "Ошибка в строке {0}"),
    ("Network and the plugin catalog", "Сеть и каталог плагинов"),
    ("Within reach", "Доступны"),
    ("No repository in the project", "В проекте нет репозитория"),
    ("Works", "Работает"),
    ("Needs Git Bash", "Нужен Git Bash"),
    ("Doesn't answer", "Не отвечает"),
    ("Language servers", "Языковые серверы"),
    ("Facts for a report", "Сведения для отчёта"),
    (
        "The version, the system, the agents and the plugins",
        "Версия, система, агенты и плагины",
    ),
    ("The last one: {0}", "Последний: {0}"),
    ("Flux's log", "Журнал Flux"),
    (
        "For a report, with the crash reports",
        "Для сообщения о проблеме, вместе с отчётами о падениях",
    ),
    ("A form on GitHub", "Форма на GitHub"),
    (
        "A form on GitHub, with the version, the system and the plugins filled in",
        "Форма на GitHub с версией, системой и плагинами",
    ),
    ("What to improve or add", "Что улучшить или добавить"),
    ("How something works", "Как что-то работает"),
    ("log crash", "log crash журнал лог сбой падение"),
    ("issue feedback", "issue feedback ошибка обратная связь"),
    ("json settings.json", "json settings.json файл настройки"),
    (
        "git network check",
        "git network check сеть проверка окружение",
    ),
    // --- About ---
    ("Version {0}", "Версия {0}"),
    ("Version {0} · Beta", "Версия {0} · Бета"),
    (
        "A fast, minimal code editor with agents",
        "Быстрый минималистичный редактор кода с агентами",
    ),
    ("Facts", "Сведения"),
    ("Getting Help", "Помощь"),
    ("Copy Facts", "Скопировать сведения"),
    (
        "The version, the system, the computer, the agents and the plugins — for a report",
        "Версия, система, компьютер, агенты и плагины — для сообщения о проблеме",
    ),
    (
        "First steps, agents, Git and plugins",
        "Первые шаги, агенты, Git и плагины",
    ),
    (
        "The keys worth remembering",
        "Клавиши, которые стоит запомнить",
    ),
    ("Version, system and license", "Версия, система и лицензия"),
    (
        "Copied with one click for a report",
        "Копируются одним щелчком — для отчёта об ошибке",
    ),
    (
        "macos windows computer developer github",
        "macos windows github компьютер разработчик код",
    ),
    (
        "Welcome Guide and keyboard shortcuts",
        "Гайд и сочетания клавиш",
    ),
    ("help keys", "help keys помощь клавиши"),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[
    ("{n} window", ["{n} окно", "{n} окна", "{n} окон"]),
    (
        "{n} crash report",
        [
            "{n} отчёт о падении",
            "{n} отчёта о падениях",
            "{n} отчётов о падениях",
        ],
    ),
];
