// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/readbluelockmangaonline and lib-multisrc/mangacatalog.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.readbluelockmangaonline";
const NAME: &str = "Read Blue Lock Manga Online";
const LANG: &str = "en";
const SITE: &str = "https://ww3.bluelockread.com";
const BASE: &str = "https://ww3.bluelockread.com";
const SLUG: &str = "readbluelockmangaonline";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Read Blue Lock Manga Online · en · manga";
const MATURE: bool = false;
const LATEST: bool = false;
const TITLES: &[(&str, &str)] = &[
    ("Blue Lock", "/manga/blue-lock/"),
    ("Blue Lock: Episode Nagi", "/manga/blue-lock-episode-nagi/"),
    (
        "Another Blue Lock: Episode Omotesando",
        "/manga/another-blue-lock-episode-omotesando/",
    ),
    (
        "Another Blue Lock: Episode Harajuku",
        "/manga/another-blue-lock-episode-harajuku/",
    ),
    (
        "Blue Lock Full Color Selection",
        "/manga/blue-lock-full-color-selection/",
    ),
    (
        "Blue Lock Character Book EGOIST BIBLE",
        "/manga/blue-lock-character-book-egoist-bible/",
    ),
    ("Blue Lock Light Novel", "/manga/blue-lock-light-novel/"),
    ("Super Ball Girls", "/manga/super-ball-girls/"),
    ("Jagaaaaaan", "/manga/jagaaaaaan/"),
    ("Grashros", "/manga/grashros/"),
    ("We Did It", "/manga/bokutachi-ga-yarimashita/"),
    ("Billion Dogs", "/manga/billion-dogs/"),
    ("Like God Says", "/manga/kamisama-no-iutoori/"),
    (
        "As The Gods Will - The Second Series",
        "/manga/kamisama-no-iutoori-ii/",
    ),
    ("As The Gods Will Zero", "/manga/kamisama-no-iutoori-0/"),
    ("Dolly Kill Kill", "/manga/dolly-kill-kill/"),
    ("Tesla Note", "/manga/tesla-note/"),
    ("Invisible Joe", "/manga/invisible-joe/"),
    ("Embers", "/manga/embers/"),
    ("Aoku Somero", "/manga/aoku-somero/"),
];

#[path = "../../../../../templates/mihon_mangacatalog/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
