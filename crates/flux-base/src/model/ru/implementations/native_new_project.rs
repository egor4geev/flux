//! Release 0.10.0: "Start a New Project" — the form, the presets, the files it writes (part 3G).

pub(super) const STRINGS: &[(&str, &str)] = &[
    // The button of the start page, the row of the project popup, the form.
    ("Start a New Project", "Начать новый проект"),
    // The command and the Window menu's item (`workspace::NewProject`).
    ("New Project", "Новый проект"),
    ("New Project…", "Новый проект…"),
    // The fields.
    ("Project Name", "Название"),
    ("Browse…", "Обзор…"),
    ("For example, atlas", "Например, atlas"),
    ("Package identifier:", "Идентификатор пакета:"),
    (
        "The folder’s name stays “{0}”.",
        "Имя папки останется «{0}».",
    ),
    ("Location", "Расположение"),
    (
        "The project will be in a new subfolder.",
        "Проект появится в новой подпапке.",
    ),
    (
        "There is an empty folder with this name: the project will be in it.",
        "Папка с таким именем уже есть, и она пустая: проект появится в ней.",
    ),
    ("Preset", "Пресет"),
    ("First task for {0}", "Первая задача для {0}"),
    ("First task", "Первая задача"),
    ("optional", "необязательно"),
    (
        "For example, add a profile page",
        "Например, добавь страницу профиля",
    ),
    (
        "{0} will get the task in a new chat as soon as the project opens.",
        "{0} получит задачу в новом чате, как только проект откроется.",
    ),
    (
        "No agent is ready to take a task. Connect one in Settings → Agents.",
        "Нет агента, готового взять задачу. Подключите его в «Настройки → Агенты».",
    ),
    (
        "No agent is ready to take the task. Connect one in Settings → Agents, or clear the field.",
        "Нет агента, готового взять задачу. Подключите его в «Настройки → Агенты» или очистите поле.",
    ),
    // The preview.
    ("new project", "новый проект"),
    ("The folder will be empty", "Папка будет пустой"),
    ("After it is created", "После создания"),
    (
        "Flux writes only these files and runs nothing by itself.",
        "Flux запишет только эти файлы и ничего не запустит сам.",
    ),
    ("Create Project", "Создать проект"),
    ("Creating…", "Создаём…"),
    // What is wrong with the name.
    ("Enter the project’s name", "Введите название проекта"),
    (
        "Enter one folder’s name, without a path",
        "Введите имя одной папки, без пути",
    ),
    (
        "The name has a character that can’t be seen",
        "В названии есть невидимый символ",
    ),
    (
        "A folder’s name can’t have “{0}” in it",
        "В имени папки нельзя использовать «{0}»",
    ),
    (
        "Windows keeps this name for itself. Enter another one.",
        "Это имя зарезервировано в Windows. Введите другое.",
    ),
    (
        "A folder’s name can’t end with a dot",
        "Имя папки не может заканчиваться точкой",
    ),
    ("The name is too long", "Название слишком длинное"),
    // …and with the identifier.
    (
        "Latin letters, digits, “-” and “_”, a letter first. Rust’s own words can’t be used.",
        "Латинские буквы, цифры, «-» и «_», первой — буква. Служебные слова Rust не подходят.",
    ),
    (
        "Lowercase Latin letters, digits and “-”, a letter first. Rust’s own words can’t be used.",
        "Строчные латинские буквы, цифры и «-», первой — буква. Служебные слова Rust не подходят.",
    ),
    (
        "Lowercase Latin letters, digits, “-”, “_” and “.”. A dependency’s name can’t be used.",
        "Строчные латинские буквы, цифры, «-», «_» и «.». Имя зависимости не подходит.",
    ),
    (
        "The module’s path: Latin letters, digits, “-”, “_” and “.”, with “/” between names.",
        "Путь модуля: латинские буквы, цифры, «-», «_» и «.», между именами — «/».",
    ),
    // …and with the place.
    (
        "“{0}” already has a folder “{1}” with files in it. Enter another name.",
        "В «{0}» уже есть непустая папка «{1}». Введите другое название.",
    ),
    (
        "“{0}” already has a file “{1}”. Enter another name.",
        "В «{0}» уже есть файл «{1}». Введите другое название.",
    ),
    (
        "There is no folder “{0}” any more. Choose another one.",
        "Папки «{0}» больше нет. Выберите другую.",
    ),
    (
        "No access to the folder “{0}”. Choose another one, or allow access in the system settings.",
        "Нет доступа к папке «{0}». Выберите другую или разрешите доступ в настройках системы.",
    ),
    (
        "The folder dialog didn’t open",
        "Не удалось открыть окно выбора папки",
    ),
    // The write failed.
    ("The project wasn’t created: {0}.", "Проект не создан: {0}."),
    (
        "This preset is broken. Choose another one.",
        "Этот пресет повреждён. Выберите другой.",
    ),
    ("The project isn’t complete", "Проект создан не полностью"),
    (
        "Writing stopped at {0}: {1}. What was created is in {2}.",
        "Запись остановилась на файле {0}: {1}. Созданное лежит в {2}.",
    ),
    ("the disk is full", "диск переполнен"),
    ("no access", "нет доступа"),
    ("the disk is read-only", "диск доступен только для чтения"),
    (
        "something else has appeared there",
        "на его месте появилось что-то другое",
    ),
    ("Keep as Is", "Оставить как есть"),
    ("Delete What Was Created", "Удалить созданное"),
    (
        "Not everything was deleted: {0} has changed since. Look at it yourself.",
        "Удалено не всё: {0} с тех пор изменилось. Проверьте сами.",
    ),
    // The project is there.
    (
        "The project is created in {0}, but isn’t open yet.",
        "Проект создан в {0}, но ещё не открыт.",
    ),
    (
        "The first task will go once the project opens:",
        "Первая задача уйдёт, когда проект откроется:",
    ),
    ("Project “{0}” is created", "Проект «{0}» создан"),
    (
        "Next: {0}. Flux installs and runs nothing by itself.",
        "Дальше: {0}. Flux ничего не устанавливает и не запускает сам.",
    ),
    ("The first task wasn’t sent", "Первая задача не отправлена"),
    (
        "Its text waits in the new chat.",
        "Текст ждёт в новом чате.",
    ),
    (
        "Its text is in the new document.",
        "Текст — в новом документе.",
    ),
    // The presets: their groups, and the texts of `templates/projects/*/preset.toml`.
    ("Basic", "Основные"),
    ("Web", "Веб"),
    ("Backend Services", "Сервисы"),
    ("Extensions", "Расширения"),
    ("Empty Project", "Пустой проект"),
    ("A clean folder with no files", "Чистая папка без файлов"),
    (
        "For your own stack or an agent’s first task.",
        "Подойдёт для своего стека или первой задачи агенту.",
    ),
    ("Vite · an app’s interface", "Vite · интерфейс приложения"),
    (
        "A React component, an entry point and type checking. Needs Node.js 22.12+ and npm.",
        "Компонент React, точка входа и проверка типов. Нужны Node.js 22.12+ и npm.",
    ),
    (
        "Vite · a single-file component",
        "Vite · однофайловый компонент",
    ),
    (
        "A start page in Vue with TypeScript. Needs Node.js 22.12+ and npm.",
        "Стартовая страница на Vue с TypeScript. Нужны Node.js 22.12+ и npm.",
    ),
    ("Static Site", "Статический сайт"),
    ("HTML, CSS and JavaScript", "HTML, CSS и JavaScript"),
    (
        "A page with no bundler and no dependencies.",
        "Страница без сборщика и внешних зависимостей.",
    ),
    (
        "Open index.html in a browser",
        "Откройте index.html в браузере",
    ),
    (
        "An app with a /health route and a test. Needs Python 3.11+.",
        "Приложение с маршрутом /health и тестом. Нужен Python 3.11+.",
    ),
    ("Go · HTTP Service", "Go · HTTP-сервис"),
    ("net/http · a handler’s test", "net/http · тест обработчика"),
    (
        "A service with a /health route and a test, on Go’s standard library. Needs Go 1.22+.",
        "Сервис с маршрутом /health и тестом на стандартной библиотеке Go. Нужен Go 1.22+.",
    ),
    ("Cargo · a console app", "Cargo · консольное приложение"),
    (
        "A Cargo package with a program, Rust 2024 edition. Needs Rust 1.85+.",
        "Исполняемый пакет Cargo, редакция Rust 2024. Нужен Rust 1.85+.",
    ),
    ("Rust · Library", "Rust · библиотека"),
    (
        "Cargo · a library with a test",
        "Cargo · библиотека с тестом",
    ),
    (
        "A library with a public function and a unit test. Needs Rust 1.85+.",
        "Библиотека с публичной функцией и модульным тестом. Нужен Rust 1.85+.",
    ),
    ("Flux Plugin", "Плагин Flux"),
    (
        "A command, a tool window and translations, on Flux’s plugin template. Needs Rust and the wasm32-wasip2 target.",
        "Команда, окно инструмента и переводы на основе шаблона Flux. Нужны Rust и цель wasm32-wasip2.",
    ),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[];

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    /// The names that are the same in Russian.
    const SAME: &[&str] = &[
        "React + TypeScript",
        "Vue + TypeScript",
        "Python · FastAPI",
        "HTTP API · pytest",
        "Rust · CLI",
        "Rust · WASM · Plugin API 0.12",
    ];

    /// The presets' texts are data: the check of the sources doesn't see them.
    #[test]
    fn the_presets_speak_russian() {
        let presets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates/projects");
        let mut texts = 0;
        for entry in std::fs::read_dir(presets).unwrap() {
            let manifest = entry.unwrap().path().join("preset.toml");
            let Ok(manifest) = std::fs::read_to_string(manifest) else {
                continue;
            };
            for line in manifest.lines() {
                let Some((key, text)) = line.split_once(" = ") else {
                    continue;
                };
                if !matches!(key, "title" | "brief" | "description" | "hint") {
                    continue;
                }
                let text = text.trim_matches('"');
                let known = STRINGS.iter().any(|(english, _)| *english == text);
                assert!(known || SAME.contains(&text), "no Russian for {text:?}");
                texts += 1;
            }
        }
        assert_eq!(texts, 9 * 3 + 1);
    }
}
