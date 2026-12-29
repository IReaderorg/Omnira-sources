// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/readnanatsunotaizai7deadlysinsmangaonline and lib-multisrc/mangacatalog.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.readnanatsunotaizai7deadlysinsmangaonline";
const NAME: &str = "Read Nanatsu no Taizai 7 Deadly Sins Manga Online";
const LANG: &str = "en";
const SITE: &str = "https://ww8.read7deadlysins.com";
const BASE: &str = "https://ww8.read7deadlysins.com";
const SLUG: &str = "readnanatsunotaizai7deadlysinsmangaonline";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Read Nanatsu no Taizai 7 Deadly Sins Manga Online · en · manga";
const MATURE: bool = false;
const LATEST: bool = false;
const TITLES: &[(&str, &str)] = &[
    (
        "Four Horsemen of the Apocalypse",
        "/manga/four-horsemen-of-the-apocalypse/",
    ),
    ("7DS: School", "/manga/mayoe-nanatsu-no-taizai-gakuen/"),
    ("7DS:7 Days", "/manga/nanatsu-no-taizai-seven-days/"),
    (
        "7DS:Vampires",
        "/manga/nanatsu-no-taizai-vampires-of-edinburgh/",
    ),
    ("Queen of Altar", "/manga/the-queen-of-the-altar/"),
    (
        "7DS: 7 Colors",
        "/manga/nanatsu-no-taizai-nanairo-no-tsuioku/",
    ),
    (
        "7DS x FT",
        "/manga/fairy-tail-x-nanatsu-no-taizai-christmas-special/",
    ),
    ("Kongou Banchou", "/manga/kongou-banchou/"),
    (
        "7DS:7 Scars",
        "/manga/nanatsu-no-taizai-the-seven-scars-which-they-left-behind/",
    ),
    ("7 Deadly Sins", "/manga/nanatsu-no-taizai/"),
    (
        "Mokushiroku no Yonkishi",
        "/manga/four-horsemen-of-the-apocalypse/",
    ),
];

#[path = "../../../../../templates/mihon_mangacatalog/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
