//! Russian translations for breakpoints: the gutter, the settings of one, their list (0.12.0-beta.3).

pub(super) const STRINGS: &[(&str, &str)] = &[
    ("Debug", "Отладка"),
    ("Breakpoint", "Точка останова"),
    ("Breakpoints", "Точки останова"),
    ("Toggle Breakpoint", "Поставить или снять точку останова"),
    ("Show Breakpoints", "Показать точки останова"),
    ("All Breakpoints", "Все точки останова"),
    ("Condition: {0}", "Условие: {0}"),
    ("Hit Count: {0}", "Счётчик: {0}"),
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
    ("e.g. retries > 2 && failed", "Напр.: retries > 2 && failed"),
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
    // The panel: what a session is doing.
    ("Paused · {0}", "Пауза · {0}"),
    ("Paused {0}", "Пауза {0}"),
    ("Executing", "Выполняется"),
    ("breakpoint", "точка останова"),
    ("step", "шаг"),
    ("by request", "по запросу"),
    ("debugger statement", "строка debugger"),
    ("exception", "исключение"),
    ("start of the program", "начало программы"),
    ("Finished", "Завершено"),
    ("Finished · code {0}", "Завершено · код {0}"),
    ("Starting the debugger…", "Запуск отладчика…"),
    // Why there is nothing to debug.
    (
        "There is no debugger for this command",
        "Для этой команды нет отладчика",
    ),
    (
        "Flux debugs JavaScript, TypeScript, Python, Rust, Go, C, and C++. For another language, install a plugin with its debugger or describe the debugger in .flux/debug.toml.",
        "Flux отлаживает JavaScript, TypeScript, Python, Rust, Go, C и C++. Для другого языка поставьте плагин с отладчиком или опишите отладчик в .flux/debug.toml.",
    ),
    (
        "The {0} debugger couldn’t be installed",
        "Не удалось поставить отладчик {0}",
    ),
    (
        "Check your internet connection and try again.",
        "Проверьте подключение к интернету и попробуйте ещё раз.",
    ),
    (
        "See why below, then try again.",
        "Причина ниже. Устраните её и попробуйте ещё раз.",
    ),
    (
        "There is no build of it for this system. Describe another debugger in .flux/debug.toml.",
        "Для этой системы его не выпускают. Опишите другой отладчик в .flux/debug.toml.",
    ),
    (
        "The debugger needs Python 3.8 or newer",
        "Отладчику нужен Python 3.8 или новее",
    ),
    (
        "{0} isn’t on this computer",
        "На этом компьютере нет программы {0}",
    ),
    (
        "Install it, or name another program in the configuration.",
        "Установите её или укажите в конфигурации другую.",
    ),
    ("The configuration can’t run", "Конфигурация не запускается"),
    (
        "Correct it and try again.",
        "Исправьте её и попробуйте ещё раз.",
    ),
    (
        "The debugger’s settings can’t be read",
        "Не читаются настройки отладчика",
    ),
    (
        "Correct .flux/debug.toml, or the debug table of the configuration in .flux/run.toml.",
        "Исправьте .flux/debug.toml или таблицу debug у конфигурации в .flux/run.toml.",
    ),
    ("The build has failed", "Сборка не удалась"),
    (
        "Its errors are in the console.",
        "Ошибки сборки — в консоли.",
    ),
    ("There is no program to debug", "Отлаживать нечего"),
    (
        "The command builds only libraries. Choose one that runs a program or a test.",
        "Команда собирает только библиотеки. Выберите ту, что запускает программу или тест.",
    ),
    (
        "The command runs several programs",
        "Команда запускает несколько программ",
    ),
    (
        "One can be debugged at a time. Set a breakpoint in the one you need, or debug a single test.",
        "За раз отлаживается одна. Поставьте точку останова в нужной или отлаживайте один тест.",
    ),
    ("The debugger didn’t start", "Отладчик не запустился"),
    (
        "Try again. If it doesn’t help, check the command of the configuration.",
        "Попробуйте ещё раз. Если не поможет, проверьте команду конфигурации.",
    ),
    (
        "The debugger couldn’t start the program",
        "Отладчик не смог запустить программу",
    ),
    (
        "Check the command and the working folder of the configuration.",
        "Проверьте команду и рабочую папку конфигурации.",
    ),
    ("The debugger doesn’t answer", "Отладчик не отвечает"),
    (
        "Flux has waited for it and stopped it. Try again.",
        "Flux подождал и остановил его. Попробуйте ещё раз.",
    ),
    (
        "The debugger has quit",
        "Отладчик завершился раньше времени",
    ),
    (
        "The program it was running has been stopped too.",
        "Программа, которую он запускал, тоже остановлена.",
    ),
    // The panel: its parts and buttons.
    ("Stack", "Стек"),
    ("Console", "Консоль"),
    ("Breakpoints ({0})", "Точки ({0})"),
    ("Watches", "Наблюдение"),
    ("Locals", "Локальные"),
    ("Arguments", "Аргументы"),
    ("Globals", "Глобальные"),
    ("Closure", "Замыкание"),
    ("Catch Block", "Блок catch"),
    ("With Block", "Блок with"),
    ("Eval Code", "Код eval"),
    ("Module", "Модуль"),
    ("Statics", "Статические"),
    ("Registers", "Регистры"),
    ("No variables", "Переменных нет"),
    ("runs", "идёт"),
    ("no source code", "нет исходного кода"),
    ("Show more frames", "Показать ещё кадры"),
    ("Show 100 more", "Показать ещё 100"),
    ("Add an expression… (↵)", "Добавить выражение… (↵)"),
    (
        "Evaluate an expression in the current frame… (↵)",
        "Вычислить выражение в текущем кадре… (↵)",
    ),
    ("Copy Value", "Скопировать значение"),
    ("Edit Expression", "Изменить выражение"),
    ("Add to Watches", "Добавить в наблюдение"),
    ("Start Debugging", "Начать отладку"),
    ("Running and Debugging", "Запуск и отладка"),
    ("Run at the Caret", "Запустить под кареткой"),
    ("Debug at the Caret", "Отладить под кареткой"),
    ("Run to the Caret", "Выполнить до каретки"),
    ("Debug Test", "Отладить тест"),
    ("Debugger", "Отладчик"),
    ("Step Over", "Шаг с обходом"),
    ("Step Into", "Шаг с заходом"),
    ("Step Out", "Шаг с выходом"),
    ("Restart Debugging", "Перезапустить отладку"),
    ("Stop Debugging", "Остановить отладку"),
    ("Disconnect", "Отключиться"),
    (
        "Available while the program is paused",
        "Доступно, когда программа на паузе",
    ),
    ("The program is stopping", "Программа останавливается"),
    ("The program is starting", "Программа запускается"),
    ("The program has finished.", "Программа завершилась."),
    (
        "The program is running. Its calls and variables are here when it stops: press Pause or wait for a breakpoint.",
        "Программа выполняется. Стек и переменные появятся, когда она остановится: на точке останова или по кнопке паузы.",
    ),
    ("Nothing is being debugged", "Сейчас ничего не отлаживается"),
    (
        "Click the bug in the title bar, or the ▶ next to a test in the editor.",
        "Нажмите на жука в шапке окна или на ▶ рядом с тестом в редакторе.",
    ),
    ("Stop at exceptions", "Останавливаться на исключениях"),
    ("Caught Exceptions", "Перехваченные"),
    ("Uncaught Exceptions", "Неперехваченные"),
    ("Raised Exceptions", "Любые"),
    (
        "User Uncaught Exceptions",
        "Не перехваченные в коде проекта",
    ),
    ("Open .flux/debug.toml", "Открыть .flux/debug.toml"),
    (
        "Debuggers from .flux/debug.toml aren’t available: {0}",
        "Отладчики из .flux/debug.toml недоступны: {0}",
    ),
    // What starts it.
    ("Debug “{0}”", "Отладить «{0}»"),
    (
        "Nothing to debug at the caret",
        "Под кареткой нечего отлаживать",
    ),
    ("Stop the current debugging?", "Остановить текущую отладку?"),
    (
        "“{0}” is still being debugged. “{1}” will start.",
        "«{0}» ещё отлаживается. Начнётся «{1}».",
    ),
    ("Stop and Start", "Остановить и начать"),
    // Settings → Editor.
    ("Debugging", "Отладка кода"),
    (
        "Variable values in the code while debugging",
        "Значения переменных в коде при отладке",
    ),
    (
        "While the program is paused, the lines of its function show what their variables hold.",
        "Пока программа на паузе, у строк её функции видно, что лежит в переменных.",
    ),
    (
        "debugger inline values breakpoint",
        "отладчик значения переменных точка останова",
    ),
    // The console before the program runs.
    (
        "The program has no debug information: breakpoints won't stop in it. Build it with -g, and don't strip it",
        "В программе нет отладочной информации: точки останова в ней не сработают. Соберите её с -g и не удаляйте символы",
    ),
    (
        "The program has no debug information: breakpoints won't stop in it. Add debug = true to its profile in Cargo.toml",
        "В программе нет отладочной информации: точки останова в ней не сработают. Добавьте debug = true в её профиль в Cargo.toml",
    ),
    (
        "Cargo hasn't told the variables of the program: those of [env] and of build.rs may be missing",
        "Cargo не сообщил переменные программы: заданных в [env] и в build.rs может не быть",
    ),
    (
        "Chrome or Edge isn't installed: only the server is debugged, not the page",
        "Chrome и Edge не установлены: отлаживается только сервер, без страницы",
    ),
    // The core's own phrases.
    ("[Output dropped]", "[Часть вывода пропущена]"),
    (
        "Child debugger disconnected",
        "Отладчик дочернего процесса отключился",
    ),
    (
        "Child debugger timed out",
        "Отладчик дочернего процесса не ответил",
    ),
    (
        "Could not start child debugger",
        "Не удалось запустить отладчик дочернего процесса",
    ),
    (
        "The page could not be opened in the browser. Is Chrome or Edge installed?",
        "Не удалось открыть страницу в браузере. Установлен ли Chrome или Edge?",
    ),
    (
        "Conditional breakpoints are unsupported",
        "Отладчик не умеет точки с условием",
    ),
    (
        "Hit counts are unsupported",
        "Отладчик не умеет считать проходы",
    ),
    (
        "Logpoints are unsupported",
        "Отладчик не умеет точки с сообщением",
    ),
    ("Variables expired", "Значения устарели"),
    ("Frame expired", "Кадр устарел"),
    ("Frame unavailable", "Кадр недоступен"),
    (
        "Debugger stopped unexpectedly",
        "Отладчик неожиданно завершился",
    ),
    ("Missing adapter", "Нет адаптера отладки"),
    ("Missing pipes", "Нет связи с процессом отладчика"),
    (
        "Missing child adapter port",
        "Не указан порт отладчика дочернего процесса",
    ),
    (
        "Unknown child adapter host",
        "Неизвестный адрес отладчика дочернего процесса",
    ),
    ("Request refused", "Запрос отклонён"),
    ("Request timed out", "Отладчик не ответил вовремя"),
    (
        "The debugger hasn't confirmed the breakpoints in 2 seconds: the program goes on, and may pass them",
        "Отладчик за 2 секунды не подтвердил точки останова: программа идёт дальше и может их проскочить",
    ),
    (
        ".flux/debug.toml has changed since the start was approved",
        ".flux/debug.toml изменился после того, как запуск разрешили",
    ),
    (
        "Launching in a terminal is unavailable. Use the internal console.",
        "Запуск в терминале недоступен. Используйте внутреннюю консоль.",
    ),
    (
        "This client does not support the requested operation",
        "Flux не поддерживает эту операцию",
    ),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[
    (
        "Remove {n} breakpoint?",
        [
            "Убрать {n} точку останова?",
            "Убрать все {n} точки останова?",
            "Убрать все {n} точек останова?",
        ],
    ),
    (
        "{n} more library frame",
        [
            "ещё {n} кадр библиотек",
            "ещё {n} кадра библиотек",
            "ещё {n} кадров библиотек",
        ],
    ),
];

#[cfg(test)]
mod tests {
    use std::path::Path;

    use crate::model::ru::STRINGS;

    /// What the core and the installer say is data: the check of the sources doesn't see it.
    #[test]
    fn the_core_and_the_installer_speak_russian() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let read = |path: &str| std::fs::read_to_string(root.join(path)).unwrap();
        let known = |text: &str| {
            let mut entries = STRINGS.iter().flat_map(|table| table.iter());
            entries.any(|(english, _)| *english == text)
        };

        let words = read("flux-app/src/debug/model/core_words.rs");
        let (_, phrases) = words.split_once("const PHRASES").unwrap();
        let (phrases, _) = phrases.split_once("];").unwrap();
        let phrases = phrases.lines().filter_map(|line| {
            let line = line.trim().strip_prefix('"')?;
            line.strip_suffix("\",")
        });
        let mut checked = 0;
        for phrase in phrases {
            assert!(known(phrase), "no Russian for {phrase:?}");
            checked += 1;
        }
        assert!(checked > 20, "{checked} phrases of the core");

        let installer = "crates/flux-lsp/src/services/install/implementations/installation.rs";
        let reasons = read(installer);
        let reasons = reasons.split("\npub const ").skip(1).filter_map(|rest| {
            let (_, text) = rest.split_once('"')?;
            Some(text.split_once('"')?.0)
        });
        let mut checked = 0;
        for reason in reasons {
            assert!(known(reason), "no Russian for {reason:?}");
            checked += 1;
        }
        assert!(checked > 5, "{checked} reasons of the installer");
    }
}
