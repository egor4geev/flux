//! Russian translations for breakpoints: the gutter, the settings of one, their list (0.12.0-beta.3).

pub(super) const STRINGS: &[(&str, &str)] = &[
    ("Debug", "Отладка"),
    ("Breakpoint", "Точка останова"),
    ("Breakpoints", "Точки останова"),
    ("Toggle Breakpoint", "Поставить или снять точку останова"),
    ("Show Breakpoints", "Показать точки останова"),
    ("All Breakpoints", "Все точки останова"),
    ("Condition: {0}", "Условие: {0}"),
    ("Every pass: {0}", "Каждый проход: {0}"),
    ("Message: {0}", "Сообщение: {0}"),
    ("The breakpoint is off", "Выключена"),
    ("All breakpoints are muted", "Все точки приглушены"),
    (
        "The debugger didn’t set it: {0}",
        "Отладчик её не поставил: {0}",
    ),
    (
        "The debugger hasn’t set it yet",
        "Отладчик её ещё не поставил",
    ),
    (
        "The debugger will stop at line {0}",
        "Отладчик остановится на строке {0}",
    ),
    ("Set Breakpoint", "Поставить точку останова"),
    ("With Condition…", "С условием…"),
    ("With Message…", "С сообщением…"),
    ("All Breakpoints…", "Все точки останова…"),
    (
        "There is no debugger for this file",
        "Для этого файла нет отладчика",
    ),
    ("Hit Count", "Счётчик"),
    (
        "e.g. retries > 2 && code != 0",
        "Напр.: retries > 2 && code != 0",
    ),
    ("e.g. >= 3 or % 10", "Напр.: >= 3 или % 10"),
    (
        "e.g. code={parsed.code}, ms={parsed.ms}",
        "Напр.: code={parsed.code}, ms={parsed.ms}",
    ),
    (
        "Stops only when the expression is true.",
        "Останавливает, только когда выражение истинно.",
    ),
    (
        "Stops only on these passes: 5, >= 3, % 10.",
        "Останавливает только на этих проходах: 5, >= 3, % 10.",
    ),
    (
        "Prints to the debug console and doesn’t stop.",
        "Печатает в консоль отладки и не останавливает.",
    ),
    ("Turned On", "Включена"),
    ("Remove Breakpoint", "Убрать точку останова"),
    ("Close without Saving", "Закрыть без сохранения"),
    ("Breakpoint Settings", "Настройки точки останова"),
    ("Mute All", "Приглушить все"),
    ("Remove All", "Убрать все"),
    ("The file is gone", "Файла больше нет"),
    ("go to code", "к коду"),
    ("on or off", "вкл. или выкл."),
    ("remove", "убрать"),
    ("No breakpoints yet", "Точек останова пока нет"),
    (
        "Click left of a line’s number or press {0}.",
        "Щёлкните слева от номера строки или нажмите {0}.",
    ),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[(
    "Remove {n} breakpoint?",
    [
        "Убрать {n} точку останова?",
        "Убрать все {n} точки останова?",
        "Убрать все {n} точек останова?",
    ],
)];
