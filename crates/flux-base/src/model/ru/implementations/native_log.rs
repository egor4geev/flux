//! Release 0.10.0: the log, the comparison, the history and the stash (part 4B).

pub(super) const STRINGS: &[(&str, &str)] = &[
    ("Committed by {0} · {1}", "Закоммитил(а) {0} · {1}"),
    ("Checkout “{0}”", "Перейти на «{0}»"),
    ("Copy Revision Numbers", "Копировать хеши"),
    ("The first one will show up here.", "Первый появится здесь."),
    ("The file isn’t committed yet", "Файла ещё нет в коммитах"),
    (
        "Its history starts with the first commit.",
        "История начнётся с первого коммита.",
    ),
    (
        "Commit them to see where they came from.",
        "Закоммитьте их, чтобы видеть их историю.",
    ),
    ("Changed files · {0}", "Изменённые файлы · {0}"),
    ("Couldn’t read the commit", "Не удалось прочитать коммит"),
    (
        "Its message and files show up here.",
        "Здесь появятся его сообщение и файлы.",
    ),
    (
        "Its changes show up on the right.",
        "Справа появятся его изменения.",
    ),
    ("Comparison", "Сравнение"),
    ("Couldn’t compare", "Не удалось сравнить"),
    ("No such commits", "Нет таких коммитов"),
    ("Swap the Sides", "Поменять местами"),
    ("The files are the same", "Файлы совпадают"),
    (
        "The working copy is the same as {0}.",
        "Рабочая копия совпадает с {0}.",
    ),
    (
        "{0} and {1} have the same commits and files.",
        "В {0} и {1} одни и те же коммиты и файлы.",
    ),
    ("All branches", "Все ветки"),
    ("Author of the commits", "Автор коммитов"),
    ("Commits since a date", "Коммиты начиная с даты"),
    (
        "Enter the date as YYYY-MM-DD",
        "Введите дату в виде ГГГГ-ММ-ДД",
    ),
    ("YYYY-MM-DD", "ГГГГ-ММ-ДД"),
    ("Hide the branches", "Скрыть ветки"),
    ("Show the branches", "Показать ветки"),
    ("Paths in the repository", "Пути в репозитории"),
    (
        "Compare File with Local",
        "Сравнить файл с локальной версией",
    ),
    ("Couldn’t read the history", "Не удалось прочитать историю"),
    ("Files · {0}", "Файлы · {0}"),
    ("More Actions", "Другие действия"),
    ("Optional", "Необязательно"),
    (
        "The project’s changes are put aside, and the working copy becomes clean.",
        "Правки проекта будут отложены, рабочая копия станет чистой.",
    ),
    ("Open in a Big Window", "Раскрыть в окно"),
    ("Put Back under the Editor", "Вернуть под редактор"),
    (
        "The project has no Git repository",
        "В проекте нет репозитория Git",
    ),
    (
        "Open a folder with a repository: the log shows its history.",
        "Откройте папку с репозиторием: лог покажет его историю.",
    ),
    ("{0} Jan {1}", "{0} янв. {1}"),
    (
        "Your own changes are in the way: {0}. Commit or stash them first.",
        "Мешают ваши правки: {0}. Сначала закоммитьте их или уберите в stash.",
    ),
    ("{0} and {1} more", "{0} и ещё {1}"),
    ("{0} Feb {1}", "{0} февр. {1}"),
    ("{0} Mar {1}", "{0} мар. {1}"),
    ("{0} Apr {1}", "{0} апр. {1}"),
    ("{0} Jun {1}", "{0} июн. {1}"),
    ("{0} Jul {1}", "{0} июл. {1}"),
    ("{0} Aug {1}", "{0} авг. {1}"),
    ("{0} Sep {1}", "{0} сен. {1}"),
    ("{0} Oct {1}", "{0} окт. {1}"),
    ("{0} Nov {1}", "{0} нояб. {1}"),
    ("{0} Dec {1}", "{0} дек. {1}"),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[(
    "The changes in {n} file are put aside.",
    [
        "Правки в {n} файле будут отложены.",
        "Правки в {n} файлах будут отложены.",
        "Правки в {n} файлах будут отложены.",
    ],
)];
