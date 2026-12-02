//! Part «Флаг страны»: the country check itself (the coordinator).

pub(super) const STRINGS: &[(&str, &str)] = &[
    ("Claude is blocked", "Claude заблокирован"),
    ("{0} is blocked", "{0} заблокирован"),
    ("The IP address is in {0}.", "IP-адрес — {0}."),
    (
        "Flux couldn't find out the country of the IP address.",
        "Flux не смог определить страну IP-адреса.",
    ),
    (
        "{0} is blocked: the IP address is in {1}.",
        "{0} заблокирован: IP-адрес — {1}.",
    ),
    (
        "{0} is blocked: Flux couldn't find out the country of the IP address.",
        "{0} заблокирован: Flux не смог определить страну IP-адреса.",
    ),
];

pub(super) const PLURALS: &[(&str, [&str; 3])] = &[];
