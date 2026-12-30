//! Russian translations for the run panel, the marks in the code, and why a run doesn't start
//! (0.12.0-beta.2).

pub(super) const STRINGS: &[(&str, &str)] = &[
    ("Run & Tests", "Запуск и тесты"),
    ("Rerun Failed", "Перезапустить упавшие"),
    ("Edit configuration…", "Настроить конфигурацию…"),
    ("All tests", "Все тесты"),
    ("{0} ms", "{0} мс"),
    ("No test runs yet", "Нет запусков тестов"),
    (
        "Click ▶ next to a test in the editor or launch the workspace test target from the Run toolbar.",
        "Нажмите ▶ рядом с тестом в редакторе или запустите все тесты проекта из панели запуска.",
    ),
    ("Run · {0}", "Запуск · {0}"),
    ("{0} · Running…", "{0} · Идёт…"),
    ("{0} · Passed", "{0} · Прошёл"),
    ("{0} · Failed", "{0} · Упал"),
    ("Run “{0}”", "Запустить «{0}»"),
    ("Run all tests in file", "Запустить все тесты файла"),
    (
        "Nothing to run at the caret",
        "Под курсором нечего запустить",
    ),
    (
        "The configuration has no command",
        "В конфигурации нет команды",
    ),
    (
        "The command can’t be read: check its quotes",
        "Не удалось разобрать команду: проверьте кавычки",
    ),
    (
        "This command can’t run single tests: run all of them",
        "Эта команда не запускает тесты по одному: запустите все",
    ),
    (
        "A variable needs a name without “=”",
        "Переменной нужно имя без знака «=»",
    ),
    ("Save the changes?", "Сохранить изменения?"),
    ("Not saved: {0}.", "Не сохранено: {0}."),
    (
        "Two variables have the same name",
        "У двух переменных одно имя",
    ),
    (
        "No such working folder: {0}",
        "Нет такой рабочей папки: {0}",
    ),
    ("{0} has an error: {1}", "Ошибка в {0}: {1}"),
    (
        "Couldn’t read the configurations: {0}",
        "Не удалось прочитать конфигурации: {0}",
    ),
    (
        "The command didn’t start: {0}",
        "Команда не запустилась: {0}",
    ),
];
