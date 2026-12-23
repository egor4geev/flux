//! Release 0.10.0: the three search windows and the quick switch (part 1E).

pub(super) const STRINGS: &[(&str, &str)] = &[
    // The file finder.
    ("Project files", "Файлы проекта"),
    ("No files in the project yet", "В проекте пока нет файлов"),
    (
        "Files that Git ignores are not listed here.",
        "Файлы, которые игнорирует Git, здесь не показаны.",
    ),
    ("opened", "открыт"),
    ("modified", "изменён"),
    ("added", "добавлен"),
    ("removed", "удалён"),
    ("renamed", "переименован"),
    ("unversioned", "не в Git"),
    ("in conflict", "конфликт"),
    // The palette.
    (
        "The palette lists what can be done where the keyboard was.",
        "В палитре — то, что можно сделать там, где был фокус.",
    ),
    // Where its commands belong, and the commands that had no words of their own.
    ("Code Actions", "Действия с кодом"),
    ("Editor Menu", "Меню редактора"),
    ("Git Window", "Окно Git"),
    ("Git Log", "Лог Git"),
    ("Git Sync", "Git"),
    ("Region", "Страна"),
    ("Notifications Panel", "Уведомления"),
    ("Plugin Updates", "Обновления плагинов"),
    ("Hide Window", "Скрыть окно"),
    ("Toggle Git Window", "Показать или скрыть окно Git"),
    ("Toggle Commit", "Показать или скрыть коммит"),
    ("Toggle Terminal", "Показать или скрыть терминал"),
    ("Show Release Notes", "Что нового в обновлении"),
    ("Install Update", "Установить обновление"),
    ("Skip Update", "Пропустить обновление"),
    ("Restart To Update", "Перезапустить и обновить"),
    ("Check Country", "Проверить страну"),
    ("Check For Updates", "Проверить обновления"),
    ("Show Plugin Updates", "Показать обновления плагинов"),
    ("Mark All As Read", "Отметить все прочитанными"),
    ("Next Theme", "Следующая тема"),
    ("Restart Stopped", "Перезапустить остановленный"),
    ("Edit Last Message", "Изменить последнее сообщение"),
    ("Rewind Last Message", "Вернуться к последнему сообщению"),
    ("Review Last Turn", "Просмотреть изменения последнего хода"),
    ("Rollback Last Turn", "Откатить последний ход"),
    ("Diff Last Edit", "Показать последнюю правку"),
    ("Rollback Last Edit", "Откатить последнюю правку"),
    ("Open Latest", "Открыть последнюю"),
    ("Cycle Mode", "Следующий режим"),
    // Find in Files.
    ("File mask: *.rs, !tests/", "Маска: *.rs, !tests/"),
    ("file mask", "маска файлов"),
    ("Invalid file mask", "Некорректная маска файлов"),
    ("Open in Editor", "Открыть в редакторе"),
    ("Check the spelling.", "Проверьте написание."),
    (
        "Check the spelling or clear the file mask.",
        "Проверьте написание или очистите маску файлов.",
    ),
    (
        "Check the spelling, turn off Match Case, Words and Regex, or clear the file mask.",
        "Проверьте написание, отключите регистр, слова и regex или очистите маску файлов.",
    ),
    // Quick Switch and its commands in the palette.
    ("Light or Dark", "Светлая или тёмная"),
    ("Select Landscape", "Выбрать пейзаж"),
    ("Select Density", "Выбрать плотность строк"),
    ("Select Scale", "Выбрать масштаб"),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[(
    "First {n} result",
    [
        "Показан первый {n} результат",
        "Показаны первые {n} результата",
        "Показаны первые {n} результатов",
    ],
)];
