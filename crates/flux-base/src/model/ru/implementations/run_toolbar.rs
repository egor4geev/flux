//! Russian translations for the Run toolbar, popover, and configuration modal (0.12.0-beta.1).

pub(super) const STRINGS: &[(&str, &str)] = &[
    (
        "Open a project first to configure run targets",
        "Сначала откройте проект, чтобы настроить запуск",
    ),
    ("Add run config", "Добавить запуск"),
    ("Add run configuration", "Добавить конфигурацию запуска"),
    ("Exit {0}", "Код {0}"),
    ("Show output in terminal", "Показать вывод в терминале"),
    ("Filter run targets…", "Фильтр конфигураций запуска…"),
    ("Auto-detected", "Автоопределение"),
    (
        "No matching run configurations",
        "Подходящих конфигураций запуска нет",
    ),
    ("Configure runs…", "Настроить запуски…"),
    ("Edit configuration", "Редактировать конфигурацию"),
    ("Run Configurations", "Конфигурации запуска"),
    ("New configuration", "Новая конфигурация"),
    ("New Run Target", "Новая конфигурация"),
    ("Configuration name", "Название конфигурации"),
    ("Optional build command", "Команда сборки"),
    ("Key", "Ключ"),
    ("Value", "Значение"),
    ("App", "Приложение"),
    ("Test", "Тест"),
    ("Script", "Скрипт"),
    ("Working directory", "Рабочая папка"),
    ("Before launch", "Перед запуском"),
    ("Environment variables", "Переменные окружения"),
    ("Remove variable", "Удалить переменную"),
    ("Preview (.flux/run.toml)", "Предпросмотр (.flux/run.toml)"),
    (
        "Enter a configuration name",
        "Введите название конфигурации",
    ),
    ("Enter a command to run", "Введите команду для запуска"),
    (
        "Invalid command syntax: {0}",
        "Некорректный синтаксис команды: {0}",
    ),
    (
        "Cannot read .flux/run.toml: {0}",
        "Не удалось прочитать .flux/run.toml: {0}",
    ),
    (
        ".flux/run.toml was modified outside Flux. Close and reopen to reload.",
        "Файл .flux/run.toml изменён вне Flux. Закройте и откройте окно заново.",
    ),
    (
        "Could not save .flux/run.toml: {0}",
        "Не удалось сохранить .flux/run.toml: {0}",
    ),
    (
        "Cannot start run configuration",
        "Не удалось запустить конфигурацию",
    ),
    ("{0} (build)", "{0} (сборка)"),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[];
