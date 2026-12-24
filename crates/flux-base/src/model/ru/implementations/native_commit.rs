//! Release 0.10.0: the commit and the dialogs of Git (part 4A).

pub(super) const STRINGS: &[(&str, &str)] = &[
    ("Merge into “{0}”", "Слить в «{0}»"),
    ("Commit created", "Коммит создан"),
    ("Commit amended", "Коммит исправлен"),
    // Failures with a server.
    ("No connection to the server", "Нет связи с сервером"),
    ("No access to {0}", "Нет доступа к {0}"),
    ("No access to the server", "Нет доступа к серверу"),
    (
        "The server didn’t accept this computer’s key.",
        "Сервер не принял ключ этого компьютера.",
    ),
    (
        "This computer doesn’t know the server’s key: connect to it once in a terminal.",
        "Компьютер не знает ключа этого сервера: подключитесь к нему один раз в терминале.",
    ),
    (
        "The server didn’t accept the login or the token.",
        "Сервер не принял логин или токен.",
    ),
    (
        "Your account isn’t allowed to do this.",
        "У вашей учётной записи нет прав на это.",
    ),
    (
        "There is no repository at this address.",
        "По этому адресу нет репозитория.",
    ),
    (
        "Check the network and try again.",
        "Проверьте сеть и повторите.",
    ),
    (
        "The branch has commits of its own: it can’t simply move forward.",
        "У ветки есть свои коммиты: её нельзя просто перемотать вперёд.",
    ),
    (
        "Git couldn’t finish the operation.",
        "Git не смог завершить операцию.",
    ),
    // The commit panel and its window.
    (
        "There are no conflicts: the operation can go on",
        "Конфликты разрешены, можно продолжать",
    ),
    ("Renamed", "Переименован"),
    ("Not tracked", "Не отслеживается"),
    ("Conflict", "Конфликт"),
    (
        "{0} writes the message from the checked changes",
        "{0} напишет сообщение по отмеченным изменениям",
    ),
    ("Amend last", "Исправить последний"),
    (
        "Open in a big window with the diff",
        "Открыть в большом окне с диффом",
    ),
    ("Select a file", "Выберите файл"),
    (
        "Its diff shows up on the right.",
        "Справа появится его дифф.",
    ),
    ("Conflict in {0}", "Конфликт в {0}"),
    (
        "Put the common text together out of the two versions.",
        "Соберите общий текст из двух версий.",
    ),
    ("Open Changes Window", "Открыть окно «Изменения»"),
    ("Commit Window", "Окно «Изменения»"),
    // Checkout, merge, rebase, a new branch, a reset.
    ("Check out “{0}”?", "Перейти на «{0}»?"),
    (
        "The checkout would overwrite local changes: Flux can put them aside and bring them back after it.",
        "Переход перезапишет локальные изменения: Flux может отложить их и вернуть после.",
    ),
    ("Couldn't read the commits", "Не удалось прочитать коммиты"),
    (
        "The branch can't be merged as one commit",
        "Ветку нельзя слить одним коммитом",
    ),
    (
        "It conflicts with the current branch, and nothing was changed. An ordinary merge stops at the conflicts and lets you resolve them.",
        "Она конфликтует с текущей веткой, и ничего не изменено. Обычное слияние остановится на конфликтах и даст их разрешить.",
    ),
    (
        "Merged '{0}' into '{1}' as one commit",
        "«{0}» слита в «{1}» одним коммитом",
    ),
    (
        "Without a commit of its own when the branch can simply move forward",
        "Без отдельного коммита, если ветку можно перемотать вперёд",
    ),
    ("Always with a merge commit", "Всегда с коммитом слияния"),
    ("As one commit", "Одним коммитом"),
    (
        "All changes of the branch become one new commit",
        "Все изменения ветки станут одним новым коммитом",
    ),
    ("Merge Branch", "Слить"),
    ("feature/…", "feature/…"),
    (
        "The branch has no commits of its own: it simply moves forward.",
        "Своих коммитов у ветки нет: она просто перейдёт вперёд.",
    ),
    ("Rebase onto “{0}”", "Rebase на «{0}»"),
    ("Interactive…", "Интерактивный…"),
    ("Reset “{0}” to {1}", "Сбросить «{0}» на {1}"),
    // Push.
    ("Overwrite “{0}”?", "Перезаписать «{0}»?"),
    (
        "Overwrite the branches on the server?",
        "Перезаписать ветки на сервере?",
    ),
    (
        "The branch on the server becomes the same as yours, unless someone pushed to it since your last fetch.",
        "Ветка на сервере станет такой же, как ваша, если с вашего последнего fetch в неё никто ничего не отправил.",
    ),
    ("Overwrite", "Перезаписать"),
    ("Its files show up here.", "Здесь появятся его файлы."),
    ("HEAD is detached", "HEAD отсоединён"),
    (
        "Check out a branch or create a new one to push the commits.",
        "Чтобы отправить коммиты, перейдите на ветку или создайте новую.",
    ),
    ("No remotes", "Нет удалённых репозиториев"),
    (
        "Add one: git remote add origin <address>.",
        "Добавьте: git remote add origin <адрес>.",
    ),
    (
        "Everything is on the server already.",
        "Всё уже на сервере.",
    ),
    (
        "Push creates it on the server.",
        "Push создаст её на сервере.",
    ),
    ("Push rejected", "Push отклонён"),
    (
        "“{0}” has commits you don't have: update the branch, and Flux pushes it again.",
        "В «{0}» есть коммиты, которых у вас нет: обновите ветку, и Flux отправит её снова.",
    ),
    // The interactive rebase.
    ("Select one commit", "Выберите один коммит"),
    (
        "Its message shows up here.",
        "Здесь появится его сообщение.",
    ),
    ("{0}: {1} onto {2}", "{0}: {1} на {2}"),
    ("Interactive Rebase", "Интерактивный rebase"),
    // Pull and Update Project.
    ("Pull into “{0}”", "Pull в «{0}»"),
    ("Branch on the server", "Ветка на сервере"),
    (
        "How should the incoming commits join “{0}”?",
        "Как присоединить входящие коммиты к «{0}»?",
    ),
    (
        "How should the incoming commits join your branches?",
        "Как присоединить входящие коммиты к вашим веткам?",
    ),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[
    ("{n} tag", ["{n} тег", "{n} тега", "{n} тегов"]),
    (
        "{n} file with conflicts",
        [
            "{n} файл с конфликтами",
            "{n} файла с конфликтами",
            "{n} файлов с конфликтами",
        ],
    ),
    (
        "{n} commit joins the current branch.",
        [
            "{n} коммит войдёт в текущую ветку.",
            "{n} коммита войдут в текущую ветку.",
            "{n} коммитов войдут в текущую ветку.",
        ],
    ),
    (
        "{n} commit moves on top of {0}:",
        [
            "Поверх {0} перейдёт {n} коммит:",
            "Поверх {0} перейдут {n} коммита:",
            "Поверх {0} перейдут {n} коммитов:",
        ],
    ),
    (
        "{n} commit leaves the branch.",
        [
            "Из ветки уйдёт {n} коммит.",
            "Из ветки уйдут {n} коммита.",
            "Из ветки уйдут {n} коммитов.",
        ],
    ),
];
