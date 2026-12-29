// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/readsakamotodaysmangaonline and lib-multisrc/mangacatalog.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.readsakamotodaysmangaonline";
const NAME: &str = "Read Sakamoto Days Manga Online";
const LANG: &str = "en";
const SITE: &str = "https://ww3.readsakadays.com";
const BASE: &str = "https://ww3.readsakadays.com";
const SLUG: &str = "readsakamotodaysmangaonline";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Read Sakamoto Days Manga Online · en · manga";
const MATURE: bool = false;
const LATEST: bool = false;
const TITLES: &[(&str, &str)] = &[
    ("Sakamoto Days", "/manga/sakamoto-days/"),
    (
        "Sakamoto Days Digital Colored Comics",
        "/manga/sakamoto-days-digital-colored-comics/",
    ),
    (
        "Sakamoto Days: Assassin's Method",
        "/manga/sakamoto-days-assassins-method/",
    ),
    (
        "Sakamoto Days Official Fan Book",
        "/manga/sakamoto-days-official-fan-book/",
    ),
    ("Sakamoto Holidays", "/manga/sakamoto-holidays/"),
    ("Garaku", "/manga/garaku/"),
    ("Locker Room", "/manga/locker-room/"),
];

#[path = "../../../../../templates/mihon_mangacatalog/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
