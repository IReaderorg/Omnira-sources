// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/readjujutsukaisenmangaonline and lib-multisrc/mangacatalog.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.readjujutsukaisenmangaonline";
const NAME: &str = "Read Jujutsu Kaisen Manga Online";
const LANG: &str = "en";
const SITE: &str = "https://ww7.readjujutsukaisen.com";
const BASE: &str = "https://ww7.readjujutsukaisen.com";
const SLUG: &str = "readjujutsukaisenmangaonline";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Read Jujutsu Kaisen Manga Online · en · manga";
const MATURE: bool = false;
const LATEST: bool = false;
const TITLES: &[(&str, &str)] = &[
    ("Jujutsu Kaisen", "/manga/jujutsu-kaisen/"),
    ("Jujutsu Kaisen 0", "/manga/jujutsu-kaisen-0/"),
    ("JJK Colored", "/manga/jujutsu-kaisen-colored/"),
    ("Fan Scan", "/manga/jujutsu-kaisen-fan-scan/"),
    (
        "JJK Light Novel",
        "/manga/jujutsu-kaisen-first-light-novel/",
    ),
    (
        "2nd Light Novel",
        "/manga/jujutsu-kaisen-second-light-novel/",
    ),
    ("No.9", "/manga/no-9/"),
    ("Fanbook", "/manga/jujutsu-kaisen-official-fanbook/"),
];

#[path = "../../../../../templates/mihon_mangacatalog/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
