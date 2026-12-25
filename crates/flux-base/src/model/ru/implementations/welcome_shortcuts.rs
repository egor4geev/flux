//! The welcome guide's keys to remember (Help → Keyboard Shortcuts) and the pictures of version
//! control and Claude Code (part 10.7). The commands are named as the palette names them: those
//! names are in `commands.rs`, `common.rs` and the tables of their areas.

pub(super) const STRINGS: &[(&str, &str)] = &[
    // The keys slide.
    (
        "Keys Worth Remembering",
        "Сочетания, которые стоит запомнить",
    ),
    // The groups and the one command named for the slide.
    ("Code", "Код"),
    ("Windows", "Окна"),
    ("Context Actions", "Контекстные действия"),
    // The palette in the picture: what is typed in it.
    // The version control picture: the commit made, the log's older commits.
    ("Palette: shades", "Палитра: оттенки"),
    ("First commit", "Первый коммит"),
    // The Claude Code picture: the session and the message.
    (
        "The rest is in the command palette, {0}. This page opens again from Help → Keyboard Shortcuts.",
        "Остальное — в палитре команд, {0}. Снова открыть эту страницу: Справка → Сочетания клавиш.",
    ),
    ("Short #rgb", "Короткий #rgb"),
    ("Contrast", "Контраст"),
    ("Tests", "Тесты"),
    ("Theme: warm colors", "Тема: тёплые цвета"),
    ("Tests of from_hex", "Тесты from_hex"),
    (
        "Let from_hex understand #rgb",
        "Пусть from_hex понимает #rgb",
    ),
    ("Check the contrast of the text", "Проверь контраст текста"),
    ("A palette for the dark theme", "Палитра для тёмной темы"),
    ("Checking the palette…", "Проверяю палитру…"),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[(
    "{n} file changed",
    [
        "Изменён {n} файл",
        "Изменено {n} файла",
        "Изменено {n} файлов",
    ],
)];
