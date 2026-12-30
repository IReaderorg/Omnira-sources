// SPDX-License-Identifier: Apache-2.0
// Adapted from Keiyoushi src/en/mangarawclub at 79b9d048. See NOTICE.

const ID: &str = "org.omnira.en.mangarawclub";
const NAME: &str = "MangaGeko";
const LANG: &str = "en";
const SITE: &str = "https://www.mgeko.cc";
const BASE: &str = "https://www.mgeko.cc";
const SLUG: &str = "mangarawclub";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "MangaGeko · en · manga";
const MATURE: bool = true;
const LATEST: bool = true;

const LISTS: [[&str; 6]; 3] = [
    [
        "/browse-comics/data/?page={n}&sort=popular_all_time&safe_mode=1",
        ".comic-card",
        ".comic-card__title a",
        ".comic-card__title a",
        ".comic-card__cover img@data-src|src",
        "",
    ],
    [
        "/browse-comics/data/?page={n}&sort=latest&safe_mode=1",
        ".comic-card",
        ".comic-card__title a",
        ".comic-card__title a",
        ".comic-card__cover img@data-src|src",
        "",
    ],
    [
        "/search/?search={q}&results={n}",
        ".novel-item",
        "a",
        ".novel-title",
        ".novel-cover img@data-src|src",
        "nav.paging a|Next",
    ],
];
const INFO: [&str; 6] = [
    "$slug",
    ".cover img@data-src|src",
    ".author a",
    ".description",
    "",
    ".categories a[href*=genre]",
];
const INDEX: [&str; 4] = [
    "ul.chapter-list > li",
    "a",
    ".chapter-title, .chapter-number",
    ".chapter-update@datetime",
];
const REVERSE: bool = true;
const DAY_FIRST: bool = false;
const LOCKED: &str = "";
const PICTURES: &str = "#chapter-reader img";
const ATTRIBUTES: &[&str] = &["src"];
type ChoiceSet = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);
const CHOICES: &[ChoiceSet] = &[];

#[path = "../../../../../templates/mihon_english/html.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
