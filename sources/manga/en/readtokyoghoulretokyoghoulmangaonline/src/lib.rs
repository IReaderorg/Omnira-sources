// SPDX-License-Identifier: Apache-2.0
// Rust adaptation of Keiyoushi src/en/readtokyoghoulretokyoghoulmangaonline and lib-multisrc/mangacatalog.
// See NOTICE for the upstream revision and changes.

const ID: &str = "org.omnira.en.readtokyoghoulretokyoghoulmangaonline";
const NAME: &str = "Read Tokyo Ghoul Re & Tokyo Ghoul Manga Online";
const LANG: &str = "en";
const SITE: &str = "https://ww12.tokyoghoulre.com";
const BASE: &str = "https://ww12.tokyoghoulre.com";
const SLUG: &str = "readtokyoghoulretokyoghoulmangaonline";
const ORIGINS: &[&str] = &[SITE];
const KIND: &str = "manga";
const DESCRIPTION: &str = "Read Tokyo Ghoul Re & Tokyo Ghoul Manga Online · en · manga";
const MATURE: bool = false;
const LATEST: bool = false;
const TITLES: &[(&str, &str)] = &[
    ("Tokyo Ghoul", "/manga/tokyo-ghoul/"),
    ("Tokyo Ghoul Jack", "/manga/tokyo-ghoul-jack/"),
    ("Gorilla", "/manga/this-gorilla-will-die-in-1-day/"),
    ("Zakki", "/manga/tokyo-ghoul-zakki/"),
    ("Light Novel", "/manga/tokyo-ghoul-re-light-novels/"),
    ("Choujin X", "/manga/choujin-x/"),
    ("Tokyo Ghoul re", "/manga/tokyo-ghoulre/"),
];

#[path = "../../../../../templates/mihon_mangacatalog/family.rs"]
mod family;

include!("../../../../../templates/mihon_mangathemesia/reader.rs");
